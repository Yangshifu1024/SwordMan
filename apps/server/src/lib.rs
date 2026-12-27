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
    time::{Instant, MissedTickBehavior, interval, timeout},
};

const SLOTS: usize = 2048;

struct Hub {
    world: Arc<world::Host>,
    encoders: encoding::Pool,
    renewals: Option<characters::Renewals>,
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
    let hub = Arc::new(Hub {
        world: Default::default(),
        encoders: encoding::Pool::new(),
        renewals: game.clone().map(characters::Renewals::new),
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
            Duration::from_secs(2),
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
    if !send(socket, lease.welcome()).await {
        return Ok(());
    }
    // Reading, writing and lease renewal run concurrently. A slow send, a busy
    // encoder or a renewal round trip never delays reading the next input.
    let (sink, stream) = (&mut *socket).split();
    let (control, commands) = mpsc::channel::<Control>(16);
    let pending = Pending::default();
    let lease = &*lease;
    tokio::select! {
        result = read(stream, lease, hub, seat, control, &pending) => result,
        result = write(sink, hub, commands, &pending) => result,
        result = renew(lease, hub) => result,
        _ = wait_close(&mut closing) => Ok(()),
    }
}

async fn renew(lease: &Lease, hub: &Hub) -> Result<(), ErrorCode> {
    let renewals = hub.renewals.as_ref().ok_or(ErrorCode::Unavailable)?;
    let mut clock = interval(characters::RENEW_EVERY);
    clock.set_missed_tick_behavior(MissedTickBehavior::Skip);
    clock.tick().await;
    loop {
        clock.tick().await;
        renewals.renew(lease).await?;
    }
}

async fn read(
    mut stream: SplitStream<&mut WebSocket>,
    lease: &Lease,
    hub: &Hub,
    seat: &mut Option<world::Seat>,
    control: mpsc::Sender<Control>,
    pending: &Pending,
) -> Result<(), ErrorCode> {
    let mut sequence = 0;
    let mut last = Instant::now();
    let mut window = last;
    let mut count = 0;
    loop {
        let message = tokio::select! {
            message = stream.next() => message,
            _ = tokio::time::sleep_until(last + Duration::from_secs(15)) => {
                return Err(ErrorCode::Timeout);
            }
        };
        let Some(Ok(message)) = message else {
            return Ok(());
        };
        if window.elapsed() >= Duration::from_secs(1) {
            count = 0;
            window = Instant::now();
        }
        count += 1;
        if count > 90 {
            return Err(ErrorCode::RateLimit);
        }
        match message {
            Message::Close(_) => return Ok(()),
            Message::Ping(_) | Message::Pong(_) => continue,
            _ => (),
        }
        last = Instant::now();
        let received = std::time::Instant::now();
        let reply = match decode(message)? {
            Request::Join { .. } => return Err(ErrorCode::ExpectedJoin),
            Request::Ping { nonce } => Reply::Pong { nonce },
            mode @ (Request::Enter
            | Request::EnterCompact
            | Request::EnterDelta
            | Request::EnterStream
            | Request::EnterSparse
            | Request::EnterFields
            | Request::EnterMotion) => {
                if seat.is_some() {
                    return Err(ErrorCode::Unsupported);
                }
                let db = hub.db.as_ref().ok_or(ErrorCode::Unavailable)?;
                let joined = hub
                    .world
                    .join(lease.entry(), lease.account as u64, db.clone())?;
                let rx = joined.rx.clone();
                *seat = Some(joined);
                if control
                    .send(Control::Seat(rx, encoding::Codec::new(mode)))
                    .await
                    .is_err()
                {
                    return Ok(());
                }
                continue;
            }
            Request::Intent(intent) => {
                if !intent.valid_for(lease.epoch as u32, sequence) {
                    return Err(ErrorCode::InvalidIntent);
                }
                sequence = intent.sequence;
                seat.as_ref()
                    .ok_or(ErrorCode::Unsupported)?
                    .send(protocol::world::Change::Keys(intent))?;
                track(pending, sequence, received);
                continue;
            }
            Request::Operation {
                epoch,
                sequence: seq,
                data,
            } => {
                if epoch != lease.epoch as u32 || seq <= sequence {
                    return Err(ErrorCode::InvalidIntent);
                }
                sequence = seq;
                seat.as_ref().ok_or(ErrorCode::Unsupported)?.send(
                    protocol::world::Change::Operation {
                        sequence: seq,
                        data,
                    },
                )?;
                track(pending, sequence, received);
                continue;
            }
        };
        // Replies are small and rare. Never wait for a stalled writer.
        match control.try_send(Control::Reply(reply)) {
            Ok(()) | Err(mpsc::error::TrySendError::Full(_)) => {}
            Err(mpsc::error::TrySendError::Closed(_)) => return Ok(()),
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
) -> Result<(), ErrorCode> {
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
                let frame = update?;
                let ack = frame.ack;
                let identity = (frame.actor, frame.epoch, frame.tick);
                let encoding = ack_trace::enabled().then(std::time::Instant::now);
                let (rx, codec) = output.take().expect("seat output");
                let (next, message) = hub.encoders.encode(codec, frame).await?;
                output = Some((rx, next));
                let started = std::time::Instant::now();
                if !matches!(timeout(Duration::from_secs(2), sink.send(message)).await, Ok(Ok(()))) {
                    return Err(ErrorCode::Unavailable);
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
            timeout(Duration::from_secs(2), sink.send(message)).await,
            Ok(Ok(()))
        ) {
            return Ok(());
        }
    }
}
