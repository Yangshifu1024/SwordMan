//! Headless transport and persistent play. No access to client saves.
mod admin;
mod auth;
mod characters;
mod routes;
use characters::Lease;
use sqlx::{PgPool, postgres::PgPoolOptions};
mod session;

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
use game_core::TICK_HZ;
use protocol::{ErrorCode, MAX_BYTES, Reply, Request, VERSION};
use session::Session;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::Semaphore,
    time::{Instant, MissedTickBehavior, interval, timeout},
};

struct Hub {
    db: Option<PgPool>,
    next: AtomicU32,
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
            db: db.clone(),
            next: AtomicU32::new(1),
            slots: Arc::new(Semaphore::new(128)),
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
    let epoch = hub
        .next
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_add(1))
        .map_err(|_| busy)?;
    Ok(ws
        .max_message_size(MAX_BYTES)
        .max_frame_size(MAX_BYTES)
        .on_upgrade(move |mut socket| async move {
            let token = auth::from_cookie(&headers, false);
            if let Err(code) = run(&mut socket, epoch, hub.db.as_ref(), token).await {
                send(&mut socket, Reply::Error { code }).await;
                let _ = timeout(Duration::from_secs(1), socket.send(Message::Close(None))).await;
            }
            drop(permit);
        }))
}

// No outbound queue. A blocked write closes the connection and missed clock
// deadlines are skipped instead of flooding the socket with stale snapshots.
async fn send(socket: &mut WebSocket, reply: Reply) -> bool {
    let text = serde_json::to_string(&reply).expect("finite v1 snapshot");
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

async fn run(
    socket: &mut WebSocket,
    epoch: u32,
    db: Option<&PgPool>,
    token: Option<Vec<u8>>,
) -> Result<(), ErrorCode> {
    let first = timeout(Duration::from_secs(5), socket.recv())
        .await
        .map_err(|_| ErrorCode::Timeout)?;
    let Some(Ok(message)) = first else {
        return Ok(());
    };
    let (mut session, mut lease) = match (decode(message)?, db) {
        (Request::Hello { version: VERSION }, None) => (Session::new(epoch), None),
        (
            Request::Join {
                version: VERSION,
                ticket,
            },
            Some(db),
        ) => {
            let (lease, session) = Lease::acquire(db, &ticket, token).await?;
            (session, Some(lease))
        }
        (Request::Hello { version } | Request::Join { version, .. }, _) if version != VERSION => {
            return Err(ErrorCode::Version);
        }
        (Request::Hello { .. } | Request::Join { .. }, _) => return Err(ErrorCode::Expired),
        _ => return Err(ErrorCode::ExpectedHello),
    };
    let result = play(socket, &mut session, &mut lease).await;
    if let Some(lease) = lease {
        lease.release().await;
    }
    result
}

async fn play(
    socket: &mut WebSocket,
    session: &mut Session,
    lease: &mut Option<Lease>,
) -> Result<(), ErrorCode> {
    if !send(socket, session.welcome()).await {
        return Ok(());
    }
    let mut clock = interval(Duration::from_secs_f64(1. / f64::from(TICK_HZ)));
    clock.set_missed_tick_behavior(MissedTickBehavior::Skip);
    clock.tick().await;
    let mut last = Instant::now();
    let mut window = last;
    let mut count = 0;
    loop {
        let reply = tokio::select! {
            _ = clock.tick() => {
                if last.elapsed() >= Duration::from_secs(15) {return Err(ErrorCode::Timeout);}
                session.step()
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
                    Request::Join {..} | Request::Hello {..} => return Err(ErrorCode::ExpectedHello),
                    Request::Ping {nonce} => Some(Reply::Pong {nonce}),
                    Request::Intent(intent) => {
                        session.submit(intent)?;
                        None
                    }
                }
            }
        };
        if let (Some(lease), Some(Reply::Snapshot { tick, actors, .. })) =
            (lease.as_mut(), reply.as_ref())
        {
            lease.checkpoint(*tick, actors[0].millimetres).await?;
        }
        if let Some(reply) = reply
            && !send(socket, reply).await
        {
            return Ok(());
        }
    }
}
