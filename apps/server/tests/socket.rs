//! Real TCP upgrades and text frames, including two simultaneous connections.
use futures_util::{SinkExt, StreamExt};
use protocol::{ErrorCode, Intent, Reply, Request, VERSION};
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

async fn join(url: &str) -> (Socket, u32, String) {
    let mut socket = connect_async(url).await.unwrap().0;
    send(&mut socket, Request::Hello { version: VERSION }).await;
    let Reply::Welcome {
        epoch,
        actor,
        instance,
        version,
        tick_hz,
    } = read(&mut socket).await
    else {
        panic!("missing welcome")
    };
    assert_eq!((version, tick_hz), (VERSION, 60));
    assert!(actor.parse::<u64>().unwrap() > 0);
    (socket, epoch, instance)
}

fn movement(epoch: u32) -> Request {
    Request::Intent(Intent {
        version: VERSION,
        epoch,
        sequence: 1,
        axis: [1, 0],
        pressed: 0,
        held: 0,
        jump: false,
        medicine: false,
        travel: None,
    })
}

async fn rejected(socket: &mut Socket, expected: ErrorCode) {
    for _ in 0..60 {
        match read(socket).await {
            Reply::Snapshot { .. } => continue,
            Reply::Error { code } => {
                assert_eq!(code, expected);
                return;
            }
            reply => panic!("unexpected {reply:?}"),
        }
    }
    panic!("no rejection");
}

#[tokio::test]
async fn heartbeat_isolation_and_reconnect() {
    let url = start().await;
    let (mut a, first, room) = join(&url).await;
    let (mut b, second, other) = join(&url).await;
    assert_ne!(first, second);
    assert_ne!(room, other);
    send(&mut a, Request::Ping { nonce: 42 }).await;
    send(&mut a, movement(first)).await;
    let mut pong = false;
    let mut moved = false;
    for _ in 0..60 {
        match read(&mut a).await {
            Reply::Pong { nonce: 42 } => pong = true,
            Reply::Snapshot {
                actors,
                ack: 1,
                instance,
                ..
            } => {
                assert_eq!(instance, room);
                assert!(actors[0].millimetres[0] > 0);
                moved = true;
            }
            Reply::Snapshot { ack: 0, .. } => (),
            other => panic!("unexpected {other:?}"),
        }
        if pong && moved {
            break;
        }
    }
    assert!(pong && moved);
    let Reply::Snapshot {
        actors,
        ack,
        instance,
        ..
    } = read(&mut b).await
    else {
        panic!()
    };
    assert_eq!(instance, other);
    assert_eq!(ack, 0);
    assert_eq!(actors.len(), 1);
    assert_eq!(actors[0].millimetres, [0; 3]);
    send(&mut a, movement(first)).await;
    rejected(&mut a, ErrorCode::InvalidIntent).await;
    b.close(None).await.unwrap();
    let (mut c, epoch, _) = join(&url).await;
    assert_ne!(epoch, second);
    send(&mut c, movement(second)).await;
    rejected(&mut c, ErrorCode::InvalidIntent).await;
}

#[tokio::test]
async fn rejects_wrong_handshake_and_forged_position() {
    let url = start().await;
    for (msg, code) in [
        (Request::Hello { version: 0 }, ErrorCode::Version),
        (movement(1), ErrorCode::ExpectedHello),
    ] {
        let mut ws = connect_async(&url).await.unwrap().0;
        send(&mut ws, msg).await;
        rejected(&mut ws, code).await;
    }
    let (mut ws, epoch, _) = join(&url).await;
    let mut msg = serde_json::to_value(movement(epoch)).unwrap();
    msg["position"] = serde_json::json!([100, 0, 700]);
    ws.send(Message::text(msg.to_string())).await.unwrap();
    rejected(&mut ws, ErrorCode::Malformed).await;
}

#[tokio::test]
async fn refuses_unimplemented_actions_and_input_floods() {
    let url = start().await;
    let (mut ws, epoch, _) = join(&url).await;
    let Request::Intent(mut i) = movement(epoch) else {
        unreachable!()
    };
    i.medicine = true;
    send(&mut ws, Request::Intent(i)).await;
    rejected(&mut ws, ErrorCode::Unsupported).await;
    let (mut ws, epoch, _) = join(&url).await;
    for sequence in 1..=91 {
        let Request::Intent(mut i) = movement(epoch) else {
            unreachable!()
        };
        i.sequence = sequence;
        send(&mut ws, Request::Intent(i)).await;
    }
    rejected(&mut ws, ErrorCode::RateLimit).await;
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
async fn silent_connection_expires_before_entering_a_world() {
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
async fn binary_and_oversize_messages_never_reach_simulation() {
    let url = start().await;
    let (mut ws, _, _) = join(&url).await;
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
