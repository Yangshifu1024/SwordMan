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

pub fn api(state: Accounts) -> Router {
    Router::new()
        .route("/admin", get(admin::page))
        .route("/api/admin/login", post(auth::login::<true>))
        .route("/api/admin/logout", post(auth::logout::<true>))
        .route("/api/admin/performance", get(admin::performance))
        .route("/api/admin/overview", get(admin::overview))
        .route("/api/admin/accounts", post(admin::add))
        .route("/api/admin/status", post(admin::change))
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
