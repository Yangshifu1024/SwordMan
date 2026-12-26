//! Real TCP upgrades and text frames, without a configured character database.
use futures_util::{SinkExt, StreamExt};
use protocol::{ErrorCode, Reply, Request, VERSION};
use tokio::{
    net::{TcpListener, TcpStream},
    time::{Duration, timeout},
};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn start() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/ws", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, server::router()).await.unwrap() });
    url
}

async fn send(socket: &mut Socket, req: Request) {
    socket
        .send(Message::text(serde_json::to_string(&req).unwrap()))
        .await
        .unwrap();
}

async fn read(socket: &mut Socket) -> Reply {
    let message = timeout(Duration::from_secs(3), socket.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    serde_json::from_str(message.to_text().unwrap()).unwrap()
}

async fn rejected(socket: &mut Socket, code: ErrorCode) {
    assert_eq!(read(socket).await, Reply::Error { code });
}

#[tokio::test]
async fn no_anonymous_fallback_or_unverified_character() {
    let url = start().await;
    let mut socket = connect_async(&url).await.unwrap().0;
    socket
        .send(Message::text(r#"{"kind":"Hello","version":1}"#))
        .await
        .unwrap();
    rejected(&mut socket, ErrorCode::Malformed).await;
    for (version, code) in [
        (protocol::JOIN_VERSION + 1, ErrorCode::Version),
        (protocol::JOIN_VERSION, ErrorCode::Unavailable),
        (VERSION, ErrorCode::Unavailable),
    ] {
        let mut socket = connect_async(&url).await.unwrap().0;
        send(
            &mut socket,
            Request::Join {
                version,
                ticket: "invalid".into(),
            },
        )
        .await;
        rejected(&mut socket, code).await;
    }
}

#[tokio::test]
async fn requires_ticket_before_heartbeat_and_rejects_forged_fields() {
    let url = start().await;
    let mut socket = connect_async(&url).await.unwrap().0;
    send(&mut socket, Request::Ping { nonce: 1 }).await;
    rejected(&mut socket, ErrorCode::ExpectedJoin).await;
    let mut socket = connect_async(&url).await.unwrap().0;
    socket
        .send(Message::text(
            r#"{"kind":"Join","version":1,"ticket":"","position":[0,1]}"#,
        ))
        .await
        .unwrap();
    rejected(&mut socket, ErrorCode::Malformed).await;
}

#[tokio::test]
async fn cross_site_browser_upgrade_is_rejected() {
    use tokio_tungstenite::tungstenite::{Error, client::IntoClientRequest};
    let mut req = start().await.into_client_request().unwrap();
    req.headers_mut()
        .insert("Origin", "https://other.example".parse().unwrap());
    let Err(Error::Http(response)) = connect_async(req).await else {
        panic!("expected refusal")
    };
    assert_eq!(response.status(), 403);
}

#[tokio::test]
async fn silent_connection_expires_before_join() {
    let mut ws = connect_async(&start().await).await.unwrap().0;
    let frame = timeout(Duration::from_secs(8), ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Reply>(frame.to_text().unwrap()).unwrap(),
        Reply::Error {
            code: ErrorCode::Timeout
        }
    );
}

#[tokio::test]
async fn binary_and_oversize_messages_are_rejected() {
    let url = start().await;
    let mut ws = connect_async(&url).await.unwrap().0;
    ws.send(Message::binary(vec![0])).await.unwrap();
    rejected(&mut ws, ErrorCode::Malformed).await;
    let mut ws = connect_async(&url).await.unwrap().0;
    ws.send(Message::text("x".repeat(protocol::MAX_BYTES + 1)))
        .await
        .unwrap();
    assert!(matches!(
        timeout(Duration::from_secs(3), ws.next()).await.unwrap(),
        None | Some(Err(_)) | Some(Ok(Message::Close(_)))
    ));
}

#[tokio::test]
async fn graceful_shutdown_closes_sockets_and_drains() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (app, shutdown) = server::service(None);
    let stop = shutdown.stopper();
    let server_stop = stop.clone();
    let serve = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let mut rx = server_stop.subscribe();
                while !*rx.borrow_and_update() {
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            })
            .await
            .unwrap();
    });

    let url = format!("ws://{addr}/ws");
    let mut ws = connect_async(&url).await.unwrap().0;
    let _ = stop.send(true);
    let closed = timeout(Duration::from_secs(1), ws.next()).await.unwrap();
    assert!(matches!(
        closed,
        None | Some(Err(_)) | Some(Ok(Message::Close(_)))
    ));
    timeout(Duration::from_secs(1), shutdown.drain())
        .await
        .unwrap();
    timeout(Duration::from_secs(1), serve)
        .await
        .unwrap()
        .unwrap();
    assert!(
        timeout(Duration::from_secs(1), connect_async(&url))
            .await
            .unwrap()
            .is_err()
    );
}
