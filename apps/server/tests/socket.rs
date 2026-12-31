//! 无数据库的真实 TCP 监听隔离和错误路径。
use protocol::{ErrorCode, Reply, Request};
use serde_json::json;
use std::{net::SocketAddr, time::Duration};
use tokio::{
    io::AsyncWriteExt,
    net::{TcpListener, TcpStream},
    time::timeout,
};
use transport::{ACCOUNT, ADMIN, Frame, GAME, HEALTH, RESULT};

async fn start() -> (SocketAddr, SocketAddr, server::Shutdown) {
    let p = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let a = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addrs = (p.local_addr().unwrap(), a.local_addr().unwrap());
    let (service, shutdown) = server::service(None);
    tokio::spawn(async move {
        service
            .serve(p, a, tokio::sync::watch::channel(None).1)
            .await
            .unwrap()
    });
    (addrs.0, addrs.1, shutdown)
}
async fn read(s: &mut TcpStream) -> std::io::Result<Frame> {
    timeout(Duration::from_secs(8), Frame::read(s, 4096))
        .await
        .unwrap()
}
async fn rejected(addr: SocketAddr, frame: Frame, code: ErrorCode) {
    let mut s = TcpStream::connect(addr).await.unwrap();
    frame.send(&mut s).await.unwrap();
    assert_eq!(
        read(&mut s).await.unwrap().parse::<Reply>().unwrap(),
        Reply::Error { code }
    );
}
#[tokio::test]
async fn no_anonymous_fallback_or_unverified_character() {
    let (p, _, _guard) = start().await;
    for (version, code) in [
        (protocol::JOIN_VERSION + 1, ErrorCode::Version),
        (protocol::JOIN_VERSION, ErrorCode::Unavailable),
        (protocol::VERSION, ErrorCode::Unavailable),
    ] {
        rejected(
            p,
            Frame::new(
                GAME,
                1,
                &Request::Join {
                    version,
                    ticket: "bad".into(),
                },
            )
            .unwrap(),
            code,
        )
        .await;
    }
}
#[tokio::test]
async fn requires_ticket_before_heartbeat_and_rejects_forged_fields() {
    let (p, _, _guard) = start().await;
    rejected(
        p,
        Frame::new(GAME, 1, &Request::Ping { nonce: 1 }).unwrap(),
        ErrorCode::ExpectedJoin,
    )
    .await;
    rejected(
        p,
        Frame::new(
            GAME,
            1,
            &json!({"kind":"Join","ticket":"bad","version":4,"position":[0,0]}),
        )
        .unwrap(),
        ErrorCode::Malformed,
    )
    .await;
}
#[tokio::test]
async fn disjoint_listeners_and_no_http_upgrade() {
    let (p, a, _guard) = start().await;
    for (addr, kind) in [(p, ADMIN), (p, HEALTH), (a, ACCOUNT), (a, GAME)] {
        let mut s = TcpStream::connect(addr).await.unwrap();
        Frame::new(kind, 9, &json!({"op":"mode"}))
            .unwrap()
            .send(&mut s)
            .await
            .unwrap();
        assert!(read(&mut s).await.is_err());
    }
    for addr in [a, p] {
        let mut s = TcpStream::connect(addr).await.unwrap();
        s.write_all(b"GET /admin HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .await
            .unwrap();
        assert!(read(&mut s).await.is_err());
    }
}
#[tokio::test]
async fn mode_and_health_are_binary_and_correlated() {
    let (p, a, _guard) = start().await;
    for (addr, kind) in [(p, ACCOUNT), (a, HEALTH)] {
        let mut s = TcpStream::connect(addr).await.unwrap();
        for id in [1, 2, 3] {
            Frame::new(kind, id, &json!({"op":"mode","data":null}))
                .unwrap()
                .send(&mut s)
                .await
                .unwrap();
            let f = read(&mut s).await.unwrap();
            assert_eq!((f.kind, f.id), (RESULT, id));
            let v = f.value().unwrap();
            if kind == HEALTH {
                assert_eq!(v["healthy"], true)
            } else {
                assert_eq!(v["persistent"], false);
                assert_eq!(v["join_version"], protocol::JOIN_VERSION);
                assert_eq!(v["min_join_version"], protocol::VERSION);
            }
        }
    }
}
#[tokio::test]
async fn silent_connection_expires_before_join() {
    let (p, _, _guard) = start().await;
    let mut s = TcpStream::connect(p).await.unwrap();
    assert_eq!(
        read(&mut s).await.unwrap().parse::<Reply>().unwrap(),
        Reply::Error {
            code: ErrorCode::Timeout
        }
    );
}
#[tokio::test]
async fn malformed_and_oversize_messages_are_rejected() {
    let (p, _, _guard) = start().await;
    rejected(
        p,
        Frame {
            kind: GAME,
            id: 0,
            body: vec![254],
        },
        ErrorCode::Malformed,
    )
    .await;
    let mut s = TcpStream::connect(p).await.unwrap();
    Frame::new(GAME, 0, &"x".repeat(protocol::MAX_BYTES + 1))
        .unwrap()
        .send(&mut s)
        .await
        .unwrap();
    assert!(read(&mut s).await.is_err());
}
#[tokio::test]
async fn graceful_shutdown_closes_sockets_and_drains() {
    let (p, a, shutdown) = start().await;
    let mut s = TcpStream::connect(p).await.unwrap();
    let mut admin = TcpStream::connect(a).await.unwrap();
    timeout(Duration::from_secs(2), shutdown.drain())
        .await
        .unwrap();
    assert!(read(&mut s).await.is_err());
    assert!(read(&mut admin).await.is_err());
}
#[tokio::test]
async fn reject_nonlocal_cleartext_or_nonlocal_admin() {
    for (player, admin) in [("0.0.0.0:0", "127.0.0.1:0"), ("127.0.0.1:0", "0.0.0.0:0")] {
        let (s, _guard) = server::service(None);
        let p = TcpListener::bind(player).await.unwrap();
        let a = TcpListener::bind(admin).await.unwrap();
        assert!(
            s.serve(p, a, tokio::sync::watch::channel(None).1)
                .await
                .is_err()
        )
    }
}
