use crate::{
    admin,
    auth::{self, Accounts},
    characters,
};
use axum::{
    Router,
    extract::{DefaultBodyLimit, Request},
    http::{Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};

async fn guard(req: Request, next: Next) -> Response {
    // Cross-site forms cannot set the custom header. No CORS preflights are granted.
    if req.method() == Method::POST
        && req
            .headers()
            .get("x-swordman")
            .and_then(|h| h.to_str().ok())
            != Some("1")
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut response = next.run(req).await;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    response
        .headers_mut()
        .insert("x-frame-options", "DENY".parse().unwrap());
    response
        .headers_mut()
        .insert("x-content-type-options", "nosniff".parse().unwrap());
    response
}

const DEFAULT_ADMIN_PATH: &str = "/admin";
const RESERVED_PREFIXES: &[&str] = &[
    "api",
    "ws",
    "healthz",
    "mode",
    "register",
    "login",
    "logout",
    "me",
    "characters",
    "play",
];

pub fn parse_admin_path(raw: Option<&str>) -> Result<String, String> {
    let Some(raw) = raw else {
        return Ok(DEFAULT_ADMIN_PATH.into());
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(DEFAULT_ADMIN_PATH.into());
    }
    let stripped = trimmed.trim_matches('/');
    if stripped.is_empty() {
        return Err("invalid ADMIN_PATH".into());
    }
    let segments: Vec<&str> = stripped.split('/').collect();
    if segments.iter().any(|segment| {
        segment.is_empty()
            || !segment
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    }) {
        return Err("invalid ADMIN_PATH".into());
    }
    let first = segments[0].to_ascii_lowercase();
    if RESERVED_PREFIXES.contains(&first.as_str()) {
        return Err("ADMIN_PATH uses a reserved route prefix".into());
    }
    let normalized = format!("/{}", segments.join("/"));
    if normalized.len() > 64 {
        return Err("ADMIN_PATH exceeds 64 characters".into());
    }
    Ok(normalized)
}

pub fn admin_path_from_env() -> Result<String, String> {
    match std::env::var("ADMIN_PATH") {
        Ok(value) => parse_admin_path(Some(&value)),
        Err(std::env::VarError::NotPresent) => Ok(DEFAULT_ADMIN_PATH.into()),
        Err(std::env::VarError::NotUnicode(_)) => Err("invalid ADMIN_PATH".into()),
    }
}

pub fn api(state: Accounts, admin_path: &str) -> Router {
    let admin_path = parse_admin_path(Some(admin_path)).expect("validated ADMIN_PATH");
    let admin_slash = format!("{admin_path}/");
    let admin_api = |suffix: &str| format!("/api{admin_path}/{suffix}");
    Router::new()
        .route(&admin_path, get(admin::page))
        .route(&admin_slash, get(admin::page))
        .route(&admin_api("login"), post(auth::login::<true>))
        .route(&admin_api("logout"), post(auth::logout::<true>))
        .route(&admin_api("performance"), get(admin::performance))
        .route(&admin_api("overview"), get(admin::overview))
        .route(&admin_api("accounts"), post(admin::add))
        .route(&admin_api("status"), post(admin::change))
        .route("/api/register", post(auth::register))
        .route("/api/login", post(auth::login::<false>))
        .route("/api/logout", post(auth::logout::<false>))
        .route("/api/me", get(auth::me))
        .route(
            "/api/characters",
            get(characters::list).post(characters::create),
        )
        .route("/api/play", post(characters::play))
        .layer(DefaultBodyLimit::max(4096))
        .layer(middleware::from_fn(guard))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::postgres::PgPoolOptions;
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
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://postgres@127.0.0.1:1/unused")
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
}
