use super::*;
use sqlx::mysql::MySqlPoolOptions;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

#[test]
fn parse_admin_path_normalizes_and_validates() {
    assert_eq!(parse_admin_path(None).unwrap(), "/admin");
    assert_eq!(parse_admin_path(Some("")).unwrap(), "/admin");
    assert_eq!(parse_admin_path(Some("   ")).unwrap(), "/admin");
    assert_eq!(parse_admin_path(Some("ops-panel")).unwrap(), "/ops-panel");
    assert_eq!(
        parse_admin_path(Some("/ops_panel/console/")).unwrap(),
        "/ops_panel/console"
    );
    for bad in [
        "/",
        "///",
        "/a//b",
        "/../admin",
        "/a.b",
        "/api",
        "/api/admin",
        "/WS/admin",
        "/healthz",
        "/login",
        "/characters/1",
        "/ops panel",
        "/ops?x=1",
        "/ops#frag",
        &format!("/{}", "a".repeat(64)),
    ] {
        assert!(parse_admin_path(Some(bad)).is_err(), "{bad:?}");
    }
}

async fn raw_http(addr: std::net::SocketAddr, request: &str) -> String {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await.unwrap();
    String::from_utf8_lossy(&buf).into_owned()
}

#[tokio::test]
async fn custom_admin_path_hides_default_routes_and_keeps_csrf_guard() {
    let pool = MySqlPoolOptions::new()
        .connect_lazy("mysql://swordman@127.0.0.1:1/unused")
        .unwrap();
    let (app, _shutdown) = crate::service_with_admin_path(Some(pool), "/ops-secret");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let page = raw_http(
        addr,
        "GET /ops-secret HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(page.starts_with("HTTP/1.1 200 "), "{page}");
    assert!(page.contains("const apiBase="));

    let page_slash = raw_http(
        addr,
        "GET /ops-secret/ HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(page_slash.starts_with("HTTP/1.1 200 "), "{page_slash}");

    let default_page = raw_http(
        addr,
        "GET /admin HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(default_page.starts_with("HTTP/1.1 404 "), "{default_page}");

    let default_api = raw_http(
        addr,
        "GET /api/admin/overview HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(default_api.starts_with("HTTP/1.1 404 "), "{default_api}");

    let custom_api = raw_http(
        addr,
        "GET /api/ops-secret/overview HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(custom_api.starts_with("HTTP/1.1 401 "), "{custom_api}");

    let csrf_rejected = raw_http(
        addr,
        "POST /api/ops-secret/login HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
    )
    .await;
    assert!(
        csrf_rejected.starts_with("HTTP/1.1 403 "),
        "{csrf_rejected}"
    );

    task.abort();
}

#[tokio::test]
async fn mode_endpoint_exposes_version_negotiation_fields() {
    let (app, _shutdown) = crate::service(None);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let response = raw_http(
        addr,
        "GET /api/mode HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(response.starts_with("HTTP/1.1 200 "), "{response}");
    assert!(
        response
            .to_ascii_lowercase()
            .contains("cache-control: no-store"),
        "{response}"
    );
    let body = response.split("\r\n\r\n").nth(1).unwrap_or_default();
    let value: serde_json::Value = serde_json::from_str(body).unwrap();
    assert_eq!(value["persistent"], false);
    assert_eq!(value["server_version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(value["join_version"], protocol::JOIN_VERSION);
    assert_eq!(value["min_join_version"], protocol::VERSION);

    task.abort();
}
