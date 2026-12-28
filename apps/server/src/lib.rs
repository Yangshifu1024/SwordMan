//! Headless transport and persistent play. No access to client saves.
mod ack_trace;
mod admin;
mod auth;
mod characters;
mod checkpoints;
mod encoding;
mod metrics;
mod routes;
mod world;
use characters::Lease;
use sqlx::{MySqlPool, mysql::MySqlPoolOptions};

use axum::{
    Router,
    extract::{
        State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::{
        HeaderMap, StatusCode,
        header::{HOST, ORIGIN},
    },
    response::Response,
    routing::get,
};

use protocol::{ErrorCode, MAX_BYTES, Reply, Request, VERSION};

use futures_util::{
    SinkExt, StreamExt,
    stream::{SplitSink, SplitStream},
};
use std::{collections::VecDeque, sync::Arc, time::Duration};
use tokio::{
    sync::{Semaphore, mpsc, watch},
    time::{Instant, timeout},
};

const SLOTS: usize = 2048;

struct Hub {
    world: Arc<world::Host>,
    encoders: encoding::Pool,
    renewals: Option<characters::Renewals>,
    renewals_db: Option<MySqlPool>,
    db: Option<MySqlPool>,
    closing: watch::Receiver<bool>,
    slots: Arc<Semaphore>,
}

pub struct Shutdown {
    stop: Arc<watch::Sender<bool>>,
    hub: Arc<Hub>,
    accounts: Option<MySqlPool>,
}

impl Shutdown {
    pub fn stopper(&self) -> Arc<watch::Sender<bool>> {
        self.stop.clone()
    }

    pub async fn drain(self) {
        let _ = self.stop.send(true);
        let _ = timeout(
            Duration::from_secs(10),
            self.hub.slots.acquire_many(SLOTS as u32),
        )
        .await;
        if let Some(thread) = self.hub.world.close() {
            let _ = timeout(
                Duration::from_secs(2),
                tokio::task::spawn_blocking(move || {
                    let _ = thread.join();
                }),
            )
            .await;
        }
        if let Some(db) = &self.hub.renewals_db {
            db.close().await;
        }
        if let Some(db) = &self.hub.db {
            db.close().await;
        }
        if let Some(db) = &self.accounts {
            db.close().await;
        }
    }
}

fn configure_pool(options: MySqlPoolOptions) -> MySqlPoolOptions {
    options.after_connect(|conn, _| {
        Box::pin(async move {
            sqlx::query("SET SESSION time_zone = '+00:00', SESSION transaction_isolation = 'READ-COMMITTED'")
                .execute(conn)
                .await?;
            Ok(())
        })
    })
}

pub async fn connect(url: &str) -> Result<MySqlPool, Box<dyn std::error::Error>> {
    let db = configure_pool(
        MySqlPoolOptions::new()
            .max_connections(12)
            .acquire_timeout(Duration::from_secs(4)),
    )
    .connect(url)
    .await?;
    sqlx::migrate!().run(&db).await?;
    Ok(db)
}

pub async fn bootstrap(db: &MySqlPool, username: String, password: String) -> Result<(), String> {
    auth::Accounts::new(db.clone(), Default::default())
        .bootstrap(auth::Credentials { username, password })
        .await
        .map_err(|e| e.1)
}

pub fn router() -> Router {
    application(None)
}

pub fn application(db: Option<MySqlPool>) -> Router {
    service(db).0
}

pub use routes::{admin_path_from_env, parse_admin_path};

pub fn service(db: Option<MySqlPool>) -> (Router, Shutdown) {
    service_with_admin_path(db, "/admin")
}

pub fn service_with_admin_path(db: Option<MySqlPool>, admin_path: &str) -> (Router, Shutdown) {
    let persistent = db.is_some();
    let probe = db.clone();
    let (stop, closing) = watch::channel(false);
    let stop = Arc::new(stop);
    let health_closing = closing.clone();
    // Bound game connections independently of account and admin traffic.
    let game = db.as_ref().map(|pool| {
        configure_pool(
            MySqlPoolOptions::new()
                .max_connections(8)
                // The pool tests on release. Avoid a second round trip on
                // immediate reuse, but still check idle sockets before checkout.
                .test_before_acquire(false)
                .before_acquire(|conn, meta| {
                    Box::pin(async move {
                        if meta.idle_for >= Duration::from_secs(1) {
                            sqlx::Connection::ping(conn).await?;
                        }
                        Ok(true)
                    })
                })
                .acquire_timeout(Duration::from_secs(2)),
        )
        .connect_lazy_with(pool.connect_options().as_ref().clone())
    });
    // Isolate periodic lease heartbeats from checkpoint write bursts.
    let renewals_db = db.as_ref().map(|pool| {
        configure_pool(
            MySqlPoolOptions::new()
                .max_connections(2)
                .test_before_acquire(false)
                .before_acquire(|conn, meta| {
                    Box::pin(async move {
                        if meta.idle_for >= Duration::from_secs(1) {
                            sqlx::Connection::ping(conn).await?;
                        }
                        Ok(true)
                    })
                })
                .acquire_timeout(Duration::from_secs(3)),
        )
        .connect_lazy_with(pool.connect_options().as_ref().clone())
    });
    let hub = Arc::new(Hub {
        world: Default::default(),
        encoders: encoding::Pool::new(),
        renewals: renewals_db.clone().map(characters::Renewals::new),
        renewals_db,
        db: game,
        closing,
        slots: Arc::new(Semaphore::new(SLOTS)),
    });
    let health_world = hub.world.clone();
    if persistent {
        hub.world.prepare();
    }
    let mode_db = hub.db.clone();
    let app = Router::new()
        .route(
            "/healthz",
            get(move || async move {
                if *health_closing.borrow() {
                    return (StatusCode::SERVICE_UNAVAILABLE, "shutting down");
                }
                if !health_world.healthy() {
                    return (StatusCode::SERVICE_UNAVAILABLE, "world unavailable");
                }
                if let Some(db) = probe
                    && sqlx::query("SELECT 1").execute(&db).await.is_err()
                {
                    return (StatusCode::SERVICE_UNAVAILABLE, "unavailable");
                }
                (StatusCode::OK, "ok")
            }),
        )
        .route(
            "/api/mode",
            get(move || {
                let db = mode_db.clone();
                async move {
                    let min_join = if persistent {
                        min_join_version(db.as_ref())
                            .await
                            .unwrap_or(protocol::JOIN_VERSION)
                    } else {
                        VERSION
                    };
                    (
                        [("cache-control", "no-store")],
                        axum::Json(serde_json::json!({
                            "persistent": persistent,
                            "server_version": env!("CARGO_PKG_VERSION"),
                            "join_version": protocol::JOIN_VERSION,
                            "min_join_version": min_join,
                        })),
                    )
                }
            }),
        )
        .route("/ws", get(upgrade))
        .with_state(hub.clone());
    let accounts = db.clone();
    let app = if let Some(db) = db {
        tokio::spawn(auth::clean_sessions(db.clone(), Arc::downgrade(&hub.world)));
        app.merge(routes::api(
            auth::Accounts::new(db, hub.world.clone()),
            admin_path,
        ))
    } else {
        app
    };
    (
        app,
        Shutdown {
            stop,
            hub,
            accounts,
        },
    )
}

async fn upgrade(
    State(hub): State<Arc<Hub>>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<Response, StatusCode> {
    if *hub.closing.borrow() {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    // Browsers send Origin. Permit native clients without it. A reverse
    // proxy must preserve the public Host header (including any port).
    if let Some(origin) = headers.get(ORIGIN) {
        let origin = origin.to_str().map_err(|_| StatusCode::FORBIDDEN)?;
        let host = headers
            .get(HOST)
            .and_then(|h| h.to_str().ok())
            .ok_or(StatusCode::FORBIDDEN)?;
        if !["http://", "https://"]
            .iter()
            .any(|scheme| origin.strip_prefix(scheme) == Some(host))
        {
            return Err(StatusCode::FORBIDDEN);
        }
    }
    let busy = StatusCode::SERVICE_UNAVAILABLE;
    let permit = hub.slots.clone().try_acquire_owned().map_err(|_| busy)?;
    Ok(ws
        .max_message_size(MAX_BYTES)
        .max_frame_size(MAX_BYTES)
        .on_upgrade(move |mut socket| async move {
            let token = auth::from_cookie(&headers, false);
            match run(&mut socket, &hub, token).await {
                Ok(()) if *hub.closing.borrow() => {
                    let _ =
                        timeout(Duration::from_secs(1), socket.send(Message::Close(None))).await;
                }
                Ok(()) => (),
                Err(code) => {
                    send(&mut socket, Reply::Error { code }).await;
                    let _ =
                        timeout(Duration::from_secs(1), socket.send(Message::Close(None))).await;
                }
            }
            drop(permit);
        }))
}

async fn send(socket: &mut WebSocket, reply: Reply) -> bool {
    let text = serde_json::to_string(&reply).expect("serializable server reply");
    matches!(
        timeout(
            Duration::from_secs(10),
            socket.send(Message::Text(text.into()))
        )
        .await,
        Ok(Ok(()))
    )
}

fn decode(message: Message) -> Result<Request, ErrorCode> {
    let Message::Text(text) = message else {
        return Err(ErrorCode::Malformed);
    };
    serde_json::from_str(&text).map_err(|_| ErrorCode::Malformed)
}

async fn wait_close(closing: &mut watch::Receiver<bool>) {
    while !*closing.borrow_and_update() {
        if closing.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

pub async fn min_join_version(db: Option<&MySqlPool>) -> Result<u16, ErrorCode> {
    let Some(db) = db else {
        return Ok(VERSION);
    };
    if game_core::embroiderer_creation_enabled(
        std::env::var("SWORDMAN_EMBROIDERER").as_deref().ok(),
    ) || sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM characters WHERE school='Embroiderer')",
    )
    .fetch_one(db)
    .await
    .map_err(|_| ErrorCode::Unavailable)?
    {
        return Ok(protocol::JOIN_VERSION);
    }
    if game_core::umbrella_creation_enabled(std::env::var("SWORDMAN_UMBRELLA").as_deref().ok())
        || sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM characters WHERE school='Umbrella')",
        )
        .fetch_one(db)
        .await
        .map_err(|_| ErrorCode::Unavailable)?
    {
        return Ok(3);
    }
    Ok(VERSION)
}

async fn run(socket: &mut WebSocket, hub: &Hub, token: Option<Vec<u8>>) -> Result<(), ErrorCode> {
    let mut closing = hub.closing.clone();
    if *closing.borrow_and_update() {
        return Ok(());
    }
    let first = tokio::select! {
        msg = timeout(Duration::from_secs(5), socket.recv()) => msg.map_err(|_| ErrorCode::Timeout)?,
        _ = wait_close(&mut closing) => return Ok(()),
    };
    let Some(Ok(message)) = first else {
        return Ok(());
    };
    let Request::Join { version, ticket } = decode(message)? else {
        return Err(ErrorCode::ExpectedJoin);
    };
    // v2 无法解码同屏伞客，v2/v3 无法解码绣娘。仅在未开放且不存在存量职业时允许旧握手。
    if !matches!(version, VERSION..=protocol::JOIN_VERSION)
        || version < min_join_version(hub.db.as_ref()).await?
    {
        return Err(ErrorCode::Version);
    }
    let mut lease = Lease::acquire(
        hub.db.as_ref().ok_or(ErrorCode::Unavailable)?,
        &ticket,
        token,
    )
    .await?;
    let mut seat = None;
    let result = connected(socket, &mut lease, hub, &mut seat).await;
    if let Some(active) = seat {
        active.drain().await;
    }
    lease.release().await;
    result
}

/// Messages from the reader to the writer half of one connection.
enum Control {
    Seat(
        watch::Receiver<Option<Arc<protocol::world::Update>>>,
        encoding::Codec,
    ),
    Reply(Reply),
}
/// Receive times of inputs not yet acknowledged by a sent frame.
/// Shared by the two halves of one connection only; never contended.
type Pending = std::sync::Mutex<VecDeque<(u32, std::time::Instant)>>;
const PENDING_LIMIT: usize = 256;

const RENEW_RETRY_DELAY: Duration = Duration::from_secs(2);
const RENEW_MAX_FAILURES: u8 = 3;
const RENEW_SAFETY_WINDOW: Duration = Duration::from_secs(15);

struct Bucket {
    tokens: f64,
    capacity: f64,
    rate: f64,
    last: Instant,
}
impl Bucket {
    fn new(capacity: f64, rate: f64, now: Instant) -> Self {
        Self {
            tokens: capacity,
            capacity,
            rate,
            last: now,
        }
    }
    fn allow(&mut self, now: Instant) -> bool {
        let elapsed = now.saturating_duration_since(self.last).as_secs_f64();
        self.last = now;
        self.tokens = (self.tokens + elapsed * self.rate).min(self.capacity);
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

pub(crate) struct RateLimiter {
    actions: Bucket,
    pings: Bucket,
}
impl RateLimiter {
    pub(crate) fn new(now: Instant) -> Self {
        Self {
            actions: Bucket::new(180.0, 90.0, now),
            pings: Bucket::new(32.0, 8.0, now),
        }
    }
    pub(crate) fn allow_ping(&mut self, now: Instant) -> bool {
        self.pings.allow(now)
    }
    pub(crate) fn allow_action(&mut self, now: Instant) -> bool {
        self.actions.allow(now)
    }
}

type SessionExit = (Result<(), ErrorCode>, metrics::DisconnectEvent);

fn record_disconnect(
    lease: &Lease,
    started: std::time::Instant,
    reason: metrics::DisconnectEvent,
    code: Option<&ErrorCode>,
) {
    metrics::disconnect_event(reason);
    let secs = started.elapsed().as_secs_f64();
    if let Some(code) = code {
        eprintln!(
            "连接断开 角色={} 代次={} 在线={secs:.1}s 原因={} 错误码={code:?}",
            lease.actor,
            lease.epoch,
            reason.label(),
        );
    } else {
        eprintln!(
            "连接断开 角色={} 代次={} 在线={secs:.1}s 原因={}",
            lease.actor,
            lease.epoch,
            reason.label(),
        );
    }
}

async fn connected(
    socket: &mut WebSocket,
    lease: &mut Lease,
    hub: &Hub,
    seat: &mut Option<world::Seat>,
) -> Result<(), ErrorCode> {
    let mut closing = hub.closing.clone();
    if *closing.borrow_and_update() {
        return Ok(());
    }
    let started = std::time::Instant::now();
    if !send(socket, lease.welcome()).await {
        record_disconnect(
            lease,
            started,
            metrics::DisconnectEvent::WelcomeFailed,
            None,
        );
        return Ok(());
    }
    // Reading, writing and lease renewal run concurrently. A slow send, a busy
    // encoder or a renewal round trip never delays reading the next input.
    let (sink, stream) = (&mut *socket).split();
    let (control, commands) = mpsc::channel::<Control>(16);
    let pending = Pending::default();
    let lease = &*lease;
    let (result, reason) = tokio::select! {
        out = read(stream, lease, hub, seat, control, &pending) => out,
        out = write(sink, hub, commands, &pending) => out,
        out = renew(lease, hub) => out,
        _ = wait_close(&mut closing) => (Ok(()), metrics::DisconnectEvent::ServerClosing),
    };
    record_disconnect(lease, started, reason, result.as_ref().err());
    result
}

pub(crate) async fn renew_with<F, Fut>(
    actor: i64,
    epoch: i32,
    period: Duration,
    retry_delay: Duration,
    safety_window: Duration,
    mut step: F,
) -> SessionExit
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<(), ErrorCode>>,
{
    let mut last_ok = Instant::now();
    let mut failures = 0u8;
    loop {
        tokio::time::sleep(if failures == 0 { period } else { retry_delay }).await;
        match step().await {
            Ok(()) => {
                last_ok = Instant::now();
                failures = 0;
            }
            Err(ErrorCode::Unavailable)
                if failures < RENEW_MAX_FAILURES && last_ok.elapsed() < safety_window =>
            {
                failures += 1;
                metrics::disconnect_event(metrics::DisconnectEvent::RenewRetry);
                eprintln!("租约续期瞬时失败，准备重试 角色={actor} 代次={epoch} 第{failures}次");
            }
            Err(ErrorCode::Unavailable) => {
                return (
                    Err(ErrorCode::Unavailable),
                    metrics::DisconnectEvent::RenewFailed,
                );
            }
            Err(code) => {
                return (Err(code), metrics::DisconnectEvent::LeaseExpired);
            }
        }
    }
}

async fn renew(lease: &Lease, hub: &Hub) -> SessionExit {
    let Some(renewals) = hub.renewals.as_ref() else {
        return (
            Err(ErrorCode::Unavailable),
            metrics::DisconnectEvent::RenewFailed,
        );
    };
    renew_with(
        lease.actor,
        lease.epoch,
        characters::RENEW_EVERY,
        RENEW_RETRY_DELAY,
        RENEW_SAFETY_WINDOW,
        || renewals.renew(lease),
    )
    .await
}

async fn read(
    mut stream: SplitStream<&mut WebSocket>,
    lease: &Lease,
    hub: &Hub,
    seat: &mut Option<world::Seat>,
    control: mpsc::Sender<Control>,
    pending: &Pending,
) -> SessionExit {
    let mut sequence = 0;
    let mut last = Instant::now();
    let mut limiter = RateLimiter::new(last);
    loop {
        let message = tokio::select! {
            message = stream.next() => message,
            _ = tokio::time::sleep_until(last + Duration::from_secs(45)) => {
                return (Err(ErrorCode::Timeout), metrics::DisconnectEvent::ReadTimeout);
            }
        };
        let Some(Ok(message)) = message else {
            return (Ok(()), metrics::DisconnectEvent::ReadEof);
        };
        let now = Instant::now();
        match message {
            Message::Close(_) => {
                if let Some(active) = seat.as_ref() {
                    active.mark_client_close();
                }
                return (Ok(()), metrics::DisconnectEvent::ClientClose);
            }
            Message::Ping(_) | Message::Pong(_) => {
                if !limiter.allow_ping(now) {
                    return (
                        Err(ErrorCode::RateLimit),
                        metrics::DisconnectEvent::RateLimit,
                    );
                }
                last = now;
                continue;
            }
            _ => (),
        }
        last = now;
        let received = std::time::Instant::now();
        let request = match decode(message) {
            Ok(req) => req,
            Err(code) => return (Err(code), metrics::DisconnectEvent::ProtocolReject),
        };
        if let Request::Ping { nonce } = request {
            if !limiter.allow_ping(now) {
                return (
                    Err(ErrorCode::RateLimit),
                    metrics::DisconnectEvent::RateLimit,
                );
            }
            // Replies are small and rare. Never wait for a stalled writer.
            match control.try_send(Control::Reply(Reply::Pong { nonce })) {
                Ok(()) | Err(mpsc::error::TrySendError::Full(_)) => continue,
                Err(mpsc::error::TrySendError::Closed(_)) => {
                    return (Ok(()), metrics::DisconnectEvent::ReplyWriteTimeout);
                }
            }
        }
        if !limiter.allow_action(now) {
            return (
                Err(ErrorCode::RateLimit),
                metrics::DisconnectEvent::RateLimit,
            );
        }
        match request {
            Request::Ping { .. } => unreachable!(),
            Request::Join { .. } => {
                return (
                    Err(ErrorCode::ExpectedJoin),
                    metrics::DisconnectEvent::ProtocolReject,
                );
            }
            mode @ (Request::Enter
            | Request::EnterCompact
            | Request::EnterDelta
            | Request::EnterStream
            | Request::EnterSparse
            | Request::EnterFields
            | Request::EnterMotion) => {
                if seat.is_some() {
                    return (
                        Err(ErrorCode::Unsupported),
                        metrics::DisconnectEvent::ProtocolReject,
                    );
                }
                let Some(db) = hub.db.as_ref() else {
                    return (
                        Err(ErrorCode::Unavailable),
                        metrics::DisconnectEvent::ProtocolReject,
                    );
                };
                let joined = match hub
                    .world
                    .join(lease.entry(), lease.account as u64, db.clone())
                {
                    Ok(joined) => joined,
                    Err(code) => return (Err(code), metrics::DisconnectEvent::ProtocolReject),
                };
                let rx = joined.rx.clone();
                *seat = Some(joined);
                if control
                    .send(Control::Seat(rx, encoding::Codec::new(mode)))
                    .await
                    .is_err()
                {
                    return (Ok(()), metrics::DisconnectEvent::ReplyWriteTimeout);
                }
            }
            Request::Intent(intent) => {
                if !intent.valid_for(lease.epoch as u32, sequence) {
                    return (
                        Err(ErrorCode::InvalidIntent),
                        metrics::DisconnectEvent::ProtocolReject,
                    );
                }
                sequence = intent.sequence;
                let Some(active) = seat.as_ref() else {
                    return (
                        Err(ErrorCode::Unsupported),
                        metrics::DisconnectEvent::ProtocolReject,
                    );
                };
                if let Err(code) = active.send(protocol::world::Change::Keys(intent)) {
                    return (Err(code), metrics::DisconnectEvent::ProtocolReject);
                }
                track(pending, sequence, received);
            }
            Request::Operation {
                epoch,
                sequence: seq,
                data,
            } => {
                if epoch != lease.epoch as u32 || seq <= sequence {
                    return (
                        Err(ErrorCode::InvalidIntent),
                        metrics::DisconnectEvent::ProtocolReject,
                    );
                }
                sequence = seq;
                let Some(active) = seat.as_ref() else {
                    return (
                        Err(ErrorCode::Unsupported),
                        metrics::DisconnectEvent::ProtocolReject,
                    );
                };
                if let Err(code) = active.send(protocol::world::Change::Operation {
                    sequence: seq,
                    data,
                }) {
                    return (Err(code), metrics::DisconnectEvent::ProtocolReject);
                }
                track(pending, sequence, received);
            }
        }
    }
}

fn track(pending: &Pending, sequence: u32, received: std::time::Instant) {
    let mut pending = pending.lock().unwrap();
    if pending.len() == PENDING_LIMIT {
        pending.pop_front();
    }
    pending.push_back((sequence, received));
}

async fn write(
    mut sink: SplitSink<&mut WebSocket, Message>,
    hub: &Hub,
    mut commands: mpsc::Receiver<Control>,
    pending: &Pending,
) -> SessionExit {
    type Frame = Option<Arc<protocol::world::Update>>;
    let mut output: Option<(watch::Receiver<Frame>, encoding::Codec)> = None;
    loop {
        let message = tokio::select! {
            biased;
            command = commands.recv() => match command {
                Some(Control::Seat(rx, codec)) => {
                    output = Some((rx, codec));
                    continue;
                }
                Some(Control::Reply(reply)) => Message::Text(
                    serde_json::to_string(&reply)
                        .expect("serializable server reply")
                        .into(),
                ),
                // The reader finished; the select in `connected` ends too.
                None => return std::future::pending().await,
            },
            update = async {
                let Some((rx, _)) = output.as_mut() else {
                    return std::future::pending().await;
                };
                rx.changed().await.map_err(|_| ErrorCode::Expired)?;
                let latest = rx.borrow_and_update().clone();
                latest.ok_or(ErrorCode::Unavailable)
            } => {
                let frame = match update {
                    Ok(frame) => frame,
                    Err(code) => return (Err(code), metrics::DisconnectEvent::SeatClosed),
                };
                let ack = frame.ack;
                let identity = (frame.actor, frame.epoch, frame.tick);
                let encoding = ack_trace::enabled().then(std::time::Instant::now);
                let (rx, codec) = output.take().expect("seat output");
                let (next, message) = match hub.encoders.encode(codec, frame).await {
                    Ok(encoded) => encoded,
                    Err(code) => return (Err(code), metrics::DisconnectEvent::EncodeFailed),
                };
                output = Some((rx, next));
                let started = std::time::Instant::now();
                if !matches!(timeout(Duration::from_secs(15), sink.send(message)).await, Ok(Ok(()))) {
                    return (
                        Err(ErrorCode::Unavailable),
                        metrics::DisconnectEvent::FrameWriteTimeout,
                    );
                }
                metrics::elapsed("套接字发送", started);
                let mut pending = pending.lock().unwrap();
                while pending.front().is_some_and(|(seq, _)| *seq <= ack) {
                    let (sequence, received) = pending.pop_front().unwrap();
                    metrics::elapsed("输入至发送", received);
                    if let Some(encoding) = encoding {
                        let (actor, epoch, tick) = identity;
                        eprintln!("ack_send {actor} {epoch} {sequence} {tick} {} {} {} {}",
                            ack_trace::us(received), ack_trace::us(encoding),
                            ack_trace::us(started), ack_trace::us(std::time::Instant::now()));
                    }
                }
                continue;
            }
        };
        if !matches!(
            timeout(Duration::from_secs(15), sink.send(message)).await,
            Ok(Ok(()))
        ) {
            return (Ok(()), metrics::DisconnectEvent::ReplyWriteTimeout);
        }
    }
}

#[cfg(test)]
mod tests;
