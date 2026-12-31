//! Headless transport and persistent play. No access to client saves.
mod ack_trace;
mod admin;
mod auth;
mod characters;
mod checkpoints;
mod encoding;
mod metrics;
mod operations;
mod world;
use characters::Lease;
use sqlx::{MySqlPool, mysql::MySqlPoolOptions};

use protocol::{ErrorCode, MAX_BYTES, Reply, Request, VERSION};
use serde_json::{Value, json};
use std::io;
use std::{collections::VecDeque, sync::Arc, time::Duration};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::{
    sync::{Semaphore, mpsc, watch},
    time::{Instant, timeout},
};
use transport::Frame as Message;

const SLOTS: usize = 2048;

struct Hub {
    restart: Arc<std::sync::atomic::AtomicBool>,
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
    pub fn restarting(&self) -> bool {
        self.hub.restart.load(std::sync::atomic::Ordering::Acquire)
    }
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

#[derive(Clone)]
pub struct Service {
    hub: Arc<Hub>,
    accounts: Option<auth::Accounts>,
    admin_slots: Arc<Semaphore>,
}

pub fn service(db: Option<MySqlPool>) -> (Service, Shutdown) {
    let persistent = db.is_some();
    let (stop, closing) = watch::channel(false);
    let stop = Arc::new(stop);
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
        restart: Default::default(),
        world: Default::default(),
        encoders: encoding::Pool::new(),
        renewals: renewals_db.clone().map(characters::Renewals::new),
        renewals_db,
        db: game,
        closing,
        slots: Arc::new(Semaphore::new(SLOTS)),
    });
    if persistent {
        hub.world.prepare();
    }
    let accounts = db.clone().map(|db| {
        tokio::spawn(auth::clean_sessions(db.clone(), Arc::downgrade(&hub.world)));
        let accounts = auth::Accounts::new(db, hub.world.clone());
        tokio::spawn(operations::scheduler(
            accounts.clone(),
            hub.closing.clone(),
            stop.clone(),
            hub.restart.clone(),
        ));
        accounts
    });
    (
        Service {
            hub: hub.clone(),
            accounts,
            admin_slots: Arc::new(Semaphore::new(16)),
        },
        Shutdown {
            stop,
            hub,
            accounts: db,
        },
    )
}

fn response(id: u64, result: auth::Result<Value>) -> io::Result<Message> {
    let v = result.unwrap_or_else(|e| json!({"error":e.1,"code":e.0}));
    Message::new(transport::RESULT, id, &v)
}
fn form<T: serde::de::DeserializeOwned>(v: Value) -> auth::Result<T> {
    serde_json::from_value(v).map_err(|_| auth::bad("参数错误"))
}
impl Service {
    async fn account(&self, mut v: Value, token: &mut Option<Vec<u8>>) -> auth::Result<Value> {
        let op = v["op"]
            .as_str()
            .ok_or_else(|| auth::bad("缺少指令"))?
            .to_string();
        let data = v["data"].take();
        if op == "mode" {
            return Ok(
                json!({"persistent":self.accounts.is_some(),"server_version":env!("CARGO_PKG_VERSION"),
                "join_version":protocol::JOIN_VERSION,"min_join_version":min_join_version(self.hub.db.as_ref()).await.map_err(|_|auth::unavailable())?}),
            );
        }
        let state = self.accounts.as_ref().ok_or_else(auth::unavailable)?;
        if matches!(
            op.as_str(),
            "login" | "register" | "play" | "resume" | "create"
        ) {
            operations::allowed(state, &op, &data).await?;
        }
        if op == "register" || op == "login" {
            let c = form(data)?;
            let logged = if op == "login" {
                auth::login(state, c).await?
            } else {
                auth::register(state, c).await?
            };
            *token = logged["session"].as_str().map(auth::digest);
            return Ok(logged);
        }
        if op == "resume" {
            let digest = auth::digest(data["session"].as_str().ok_or_else(auth::expired)?);
            let (_, name) = state.user(&digest).await?;
            *token = Some(digest);
            return Ok(json!({"username":name}));
        }
        let secret = token.as_deref().ok_or_else(auth::expired)?;
        match op.as_str() {
            "logout" => {
                auth::logout(state, secret).await?;
                *token = None;
                Ok(json!({}))
            }
            "me" => Ok(json!({"username":state.user(secret).await?.1})),
            "list" => Ok(json!(characters::list(state, secret).await?)),
            "create" => characters::create(state, secret, form(data)?).await,
            "delete" => characters::delete(state, secret, form(data)?).await,
            "play" => characters::play(state, secret, form(data)?).await,
            "claim_all" => operations::claim_all(state, secret, data).await,
            "inbox" | "claim" | "read" | "discard" | "activities" => {
                operations::player(state, secret, &op, data).await
            }
            _ => Err(auth::bad("无效指令")),
        }
    }
    pub async fn serve(
        &self,
        player: tokio::net::TcpListener,
        admin: tokio::net::TcpListener,
        tls: watch::Receiver<Option<transport::tls::TlsAcceptor>>,
    ) -> io::Result<()> {
        if !admin.local_addr()?.ip().is_loopback() {
            return Err(io::Error::other("管理端口仅限本机"));
        }
        let local = player.local_addr()?.ip().is_loopback();
        if !local && tls.borrow().is_none() {
            return Err(io::Error::other("公网必须设置 TLS 证书"));
        }
        let mut closing = self.hub.closing.clone();
        loop {
            let (socket, operator) = tokio::select! {
                _=wait_close(&mut closing)=>return Ok(()),
                next=player.accept()=>(next?.0,false),
                next=admin.accept()=>(next?.0,true)
            };
            let slots = if operator {
                &self.admin_slots
            } else {
                &self.hub.slots
            };
            let Ok(permit) = slots.clone().try_acquire_owned() else {
                continue;
            };
            let _ = socket.set_nodelay(true);
            let this = self.clone();
            let acceptor = tls.borrow().clone();
            tokio::spawn(async move {
                let _permit = permit;
                if operator {
                    if socket.peer_addr().is_ok_and(|a| a.ip().is_loopback()) {
                        let _ = this.admin(socket).await;
                    }
                } else if let Some(acceptor) = acceptor {
                    if let Ok(Ok(stream)) =
                        timeout(Duration::from_secs(5), acceptor.accept(socket)).await
                    {
                        this.play(stream).await;
                    }
                } else if local {
                    this.play(socket).await;
                }
            });
        }
    }
    async fn admin(&self, mut socket: tokio::net::TcpStream) -> io::Result<()> {
        let mut closing = self.hub.closing.clone();
        let mut logged = false;
        let mut session = admin::Session {
            conn: auth::secret(),
            ..Default::default()
        };
        let status=async {loop {
            let msg = tokio::select! {
                _=wait_close(&mut closing)=>return Ok(()),
                r=timeout(Duration::from_secs(120),Message::read(&mut socket,transport::MAX_ADMIN))=>r??,
            };
            let result = match msg.kind {
                transport::HEALTH => {
                    let db_ok = if let Some(a) = &self.accounts {
                        sqlx::query("SELECT 1").execute(&a.db).await.is_ok()
                    } else {
                        true
                    };
                    Ok(
                        json!({"healthy":db_ok && self.hub.world.healthy() && !*closing.borrow(),"version":env!("CARGO_PKG_VERSION")}),
                    )
                }
                transport::ADMIN => match self.accounts.as_ref() {
                    Some(a) => {
                        if !logged {
                            sqlx::query("INSERT INTO admin_connections(connection_id) VALUES(?)")
                                .bind(&session.conn)
                                .execute(&a.db)
                                .await
                                .map_err(io::Error::other)?;
                            logged = true;
                        }
                        admin::dispatch(a, &mut session, msg.value()?).await
                    }
                    None => Err(auth::unavailable()),
                },
                _ => return Ok(()),
            };
            timeout(
                Duration::from_secs(5),
                response(msg.id, result)?.send(&mut socket),
            )
            .await??;
        }
        }.await;
        if logged && let Some(accounts) = &self.accounts {
            let _ = sqlx::query(
                "UPDATE admin_connections SET closed=UTC_TIMESTAMP(6) WHERE connection_id=?",
            )
            .bind(session.conn)
            .execute(&accounts.db)
            .await;
        }
        status
    }
    async fn play<S: AsyncRead + AsyncWrite + Unpin>(&self, mut socket: S) {
        let mut token = None;
        let mut closing = self.hub.closing.clone();
        let mut first = true;
        let mut limit = (Instant::now(), 0);
        loop {
            let result = tokio::select! {
                _=wait_close(&mut closing)=>return,
                m=timeout(Duration::from_secs(if first {5}else{900}),Message::read(&mut socket,MAX_BYTES))=>m,
            };
            first = false;
            let msg = match result {
                Ok(Ok(m)) => m,
                Ok(Err(_)) => return,
                Err(_) => {
                    send(
                        &mut socket,
                        Reply::Error {
                            code: ErrorCode::Timeout,
                        },
                    )
                    .await;
                    return;
                }
            };
            if msg.kind == transport::ACCOUNT {
                if limit.0.elapsed() >= Duration::from_secs(1) {
                    limit = (Instant::now(), 0)
                }
                limit.1 += 1;
                if limit.1 > 30 {
                    return;
                }
                let Ok(v) = msg.value() else { return };
                let Ok(answer) = response(msg.id, self.account(v, &mut token).await) else {
                    return;
                };
                if !matches!(
                    timeout(Duration::from_secs(5), answer.send(&mut socket)).await,
                    Ok(Ok(()))
                ) {
                    return;
                }
            } else if msg.kind == transport::GAME {
                if let Err(code) = run(&mut socket, self, token, msg).await {
                    send(&mut socket, Reply::Error { code }).await;
                }
                return;
            } else {
                return;
            }
        }
    }
}
fn game_reply(reply: Reply) -> Message {
    Message::new(transport::GAME, 0, &reply).expect("bounded game reply")
}
async fn send(socket: &mut (impl AsyncWrite + Unpin), reply: Reply) -> bool {
    matches!(
        timeout(Duration::from_secs(10), game_reply(reply).send(socket)).await,
        Ok(Ok(()))
    )
}
fn decode(message: Message) -> Result<Request, ErrorCode> {
    if message.kind != transport::GAME {
        return Err(ErrorCode::Unsupported);
    }
    message.parse().map_err(|_| ErrorCode::Malformed)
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

async fn run(
    socket: &mut (impl AsyncRead + AsyncWrite + Unpin),
    service: &Service,
    token: Option<Vec<u8>>,
    message: Message,
) -> Result<(), ErrorCode> {
    let hub = &service.hub;
    let Request::Join { version, ticket } = decode(message)? else {
        return Err(ErrorCode::ExpectedJoin);
    };
    // v2 无法解码同屏伞客，v2/v3 无法解码绣娘。仅在未开放且不存在存量职业时允许旧握手。
    if !matches!(version, VERSION..=protocol::JOIN_VERSION)
        || version < min_join_version(hub.db.as_ref()).await?
    {
        return Err(ErrorCode::Version);
    }
    let accounts = service.accounts.as_ref().ok_or(ErrorCode::Unavailable)?;
    let gate = accounts.admission.read().await;
    let mut kicks = accounts.kicks.subscribe();
    operations::allowed(accounts, "play", &Value::Null)
        .await
        .map_err(|_| ErrorCode::Unavailable)?;
    let mut lease = Lease::acquire(
        hub.db.as_ref().ok_or(ErrorCode::Unavailable)?,
        &ticket,
        token,
    )
    .await?;
    drop(gate);
    let mut seat = None;
    let account = lease.account;
    let actor = lease.actor;
    let result = tokio::select! {
        r=connected(socket,&mut lease,hub,&mut seat)=>r,
        _=async{while let Ok((owner,target))=kicks.recv().await{if owner.is_none_or(|id|id==account)&&target.is_none_or(|id|id==actor){break}}}=>Err(ErrorCode::Expired)
    };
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
    socket: &mut (impl AsyncRead + AsyncWrite + Unpin),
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
    let (stream, sink) = tokio::io::split(socket);
    let (control, commands) = mpsc::channel::<Control>(16);
    let pending = Pending::default();
    let lease = &*lease;
    let (result, reason) = tokio::select! {
        out = read(stream, lease, hub, seat, control, &pending) => out,
        out = write(sink, hub, commands, &pending, lease.actor) => out,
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
    mut stream: impl AsyncRead + Unpin,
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
            message = Message::read(&mut stream, MAX_BYTES) => message,
            _ = tokio::time::sleep_until(last + Duration::from_secs(45)) => {
                return (Err(ErrorCode::Timeout), metrics::DisconnectEvent::ReadTimeout);
            }
        };
        let Ok(message) = message else {
            return (Ok(()), metrics::DisconnectEvent::ReadEof);
        };
        let now = Instant::now();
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
            Request::Leave => {
                if let Some(active) = seat.as_ref() {
                    active.mark_client_close();
                }
                return (Ok(()), metrics::DisconnectEvent::ClientClose);
            }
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
    mut sink: impl AsyncWrite + Unpin,
    hub: &Hub,
    mut commands: mpsc::Receiver<Control>,
    pending: &Pending,
    actor: i64,
) -> SessionExit {
    let mut notices = hub.world.notices.subscribe();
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
                Some(Control::Reply(reply)) => game_reply(reply),
                // The reader finished; the select in `connected` ends too.
                None => return std::future::pending().await,
            },
            Ok((actors,text))=notices.recv()=>{
                if !actors.is_empty() && actors.binary_search(&actor).is_err() {continue;}
                match Message::new(transport::EVENT,0,&json!({"text":text.as_ref()})) {
                    Ok(notice) => notice,
                    Err(_) => return (Err(ErrorCode::Unavailable), metrics::DisconnectEvent::EncodeFailed),
                }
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
                if !matches!(timeout(Duration::from_secs(15), message.send(&mut sink)).await, Ok(Ok(()))) {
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
            timeout(Duration::from_secs(15), message.send(&mut sink)).await,
            Ok(Ok(()))
        ) {
            return (Ok(()), metrics::DisconnectEvent::ReplyWriteTimeout);
        }
    }
}

#[cfg(test)]
mod tests;
