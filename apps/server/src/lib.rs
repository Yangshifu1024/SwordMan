//! Headless transport and persistent play. No access to client saves.
mod admin;
mod auth;
mod characters;
mod checkpoints;
mod encoding;
mod metrics;
mod routes;
mod world;
use characters::Lease;
use sqlx::{PgPool, postgres::PgPoolOptions};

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

use std::{sync::Arc, time::Duration};
use tokio::{
    sync::Semaphore,
    time::{Instant, MissedTickBehavior, interval, timeout},
};

struct Hub {
    world: world::Host,
    encoders: encoding::Pool,
    renewals: Option<characters::Renewals>,
    db: Option<PgPool>,

    slots: Arc<Semaphore>,
}

pub async fn connect(url: &str) -> Result<PgPool, Box<dyn std::error::Error>> {
    let db = PgPoolOptions::new()
        .max_connections(12)
        .acquire_timeout(Duration::from_secs(4))
        .connect(url)
        .await?;
    sqlx::migrate!().run(&db).await?;
    Ok(db)
}

pub async fn bootstrap(db: &PgPool, username: String, password: String) -> Result<(), String> {
    auth::Accounts::new(db.clone())
        .bootstrap(auth::Credentials { username, password })
        .await
        .map_err(|e| e.1)
}

pub fn router() -> Router {
    application(None)
}

pub fn application(db: Option<PgPool>) -> Router {
    let persistent = db.is_some();
    let probe = db.clone();
    // Bound game connections independently of account and admin traffic.
    let game = db.as_ref().map(|pool| {
        PgPoolOptions::new()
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
            .acquire_timeout(Duration::from_secs(2))
            .connect_lazy_with(pool.connect_options().as_ref().clone())
    });
    let app = Router::new()
        .route(
            "/healthz",
            get(move || async move {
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
            get(move || async move {
                (
                    [("cache-control", "no-store")],
                    axum::Json(serde_json::json!({"persistent":persistent})),
                )
            }),
        )
        .route("/ws", get(upgrade))
        .with_state(Arc::new(Hub {
            world: Default::default(),
            encoders: encoding::Pool::new(),
            renewals: game.clone().map(characters::Renewals::new),

            db: game,

            slots: Arc::new(Semaphore::new(2048)),
        }));
    if let Some(db) = db {
        app.merge(routes::api(auth::Accounts::new(db)))
    } else {
        app
    }
}

async fn upgrade(
    State(hub): State<Arc<Hub>>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<Response, StatusCode> {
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
            if let Err(code) = run(&mut socket, &hub, token).await {
                send(&mut socket, Reply::Error { code }).await;
                let _ = timeout(Duration::from_secs(1), socket.send(Message::Close(None))).await;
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

async fn run(socket: &mut WebSocket, hub: &Hub, token: Option<Vec<u8>>) -> Result<(), ErrorCode> {
    let first = timeout(Duration::from_secs(5), socket.recv())
        .await
        .map_err(|_| ErrorCode::Timeout)?;
    let Some(Ok(message)) = first else {
        return Ok(());
    };
    let Request::Join { version, ticket } = decode(message)? else {
        return Err(ErrorCode::ExpectedJoin);
    };
    if version != VERSION {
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

async fn connected(
    socket: &mut WebSocket,
    lease: &mut Lease,
    hub: &Hub,
    seat: &mut Option<world::Seat>,
) -> Result<(), ErrorCode> {
    let mut codec = encoding::Codec::Plain;
    let mut sequence = 0;
    if !send(socket, lease.welcome()).await {
        return Ok(());
    }
    let mut clock = interval(Duration::from_secs(1));
    clock.set_missed_tick_behavior(MissedTickBehavior::Skip);
    clock.tick().await;
    let mut last = Instant::now();
    let mut window = last;
    let mut count = 0;
    loop {
        let reply = tokio::select! {
            _ = clock.tick() => {
                if last.elapsed() >= Duration::from_secs(15) {return Err(ErrorCode::Timeout);}
                hub.renewals.as_ref().ok_or(ErrorCode::Unavailable)?.renew(lease).await?;
                continue;
            }
            update=async {
                let Some(current)=seat.as_mut() else {return std::future::pending().await};
                current.rx.changed().await.map_err(|_|ErrorCode::Expired)?;
                let latest=current.rx.borrow_and_update().clone();
                latest.ok_or(ErrorCode::Unavailable)
            } => {
                let (next,message)=hub.encoders.encode(codec,update?).await?;
                codec=next;
                let started=std::time::Instant::now();
                if !matches!(timeout(Duration::from_secs(2),socket.send(message)).await,Ok(Ok(()))){
                    return Err(ErrorCode::Unavailable);
                }
                metrics::elapsed("套接字发送", started);
                continue;
            }
            message = socket.recv() => {
                let Some(Ok(message)) = message else {return Ok(())};
                if window.elapsed() >= Duration::from_secs(1) {
                    count = 0;
                    window = Instant::now();
                }
                count += 1;
                if count > 90 {return Err(ErrorCode::RateLimit);}
                match message {
                    Message::Close(_) => return Ok(()),
                    Message::Ping(_) | Message::Pong(_) => continue,
                    _ => (),
                }
                last = Instant::now();
                match decode(message)? {
                    Request::Join {..} => return Err(ErrorCode::ExpectedJoin),
                    Request::Ping {nonce} => Reply::Pong {nonce},
                    mode @ (Request::Enter | Request::EnterCompact | Request::EnterDelta
                            | Request::EnterStream | Request::EnterSparse | Request::EnterFields | Request::EnterMotion) => {
                        if seat.is_some() { return Err(ErrorCode::Unsupported); }
                        codec=encoding::Codec::new(mode);
                        let db = hub.db.as_ref().ok_or(ErrorCode::Unavailable)?;
                        *seat = Some(hub.world.join(lease.entry(), lease.account as u64, db.clone())?);
                        continue;
                    }
                    Request::Intent(intent)=> {
                        if !intent.valid_for(lease.epoch as u32, sequence) {return Err(ErrorCode::InvalidIntent);}
                        sequence=intent.sequence;
                        seat.as_ref().ok_or(ErrorCode::Unsupported)?.send(protocol::world::Change::Keys(intent))?;
                        continue;
                    }
                    Request::Operation{epoch,sequence:seq,data}=>{
                        if epoch!=lease.epoch as u32 || seq<=sequence{return Err(ErrorCode::InvalidIntent);}
                        sequence=seq;
                        seat.as_ref().ok_or(ErrorCode::Unsupported)?.send(protocol::world::Change::Operation{sequence:seq,data})?;
                        continue;
                    }
                }
            }
        };
        if !send(socket, reply).await {
            return Ok(());
        }
    }
}
