//! Headless transport. No filesystem saves, graphics or account authority.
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
    next: AtomicU32,
    slots: Arc<Semaphore>,
}

pub fn router() -> Router {
    Router::new()
        .route("/healthz", get(async || "ok"))
        .route("/ws", get(upgrade))
        .with_state(Arc::new(Hub {
            next: AtomicU32::new(1),
            slots: Arc::new(Semaphore::new(128)),
        }))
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
            if let Err(code) = run(&mut socket, epoch).await {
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

async fn run(socket: &mut WebSocket, epoch: u32) -> Result<(), ErrorCode> {
    let first = timeout(Duration::from_secs(5), socket.recv())
        .await
        .map_err(|_| ErrorCode::Timeout)?;
    let Some(Ok(message)) = first else {
        return Ok(());
    };
    match decode(message)? {
        Request::Hello { version: VERSION } => (),
        Request::Hello { .. } => return Err(ErrorCode::Version),
        _ => return Err(ErrorCode::ExpectedHello),
    }
    let mut session = Session::new(epoch);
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
                    Request::Hello {..} => return Err(ErrorCode::ExpectedHello),
                    Request::Ping {nonce} => Some(Reply::Pong {nonce}),
                    Request::Intent(intent) => {
                        session.submit(intent)?;
                        None
                    }
                }
            }
        };
        if let Some(reply) = reply
            && !send(socket, reply).await
        {
            return Ok(());
        }
    }
}
