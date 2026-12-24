use std::{env, io, net::SocketAddr};
use tokio::net::TcpListener;
use tower_http::services::ServeDir;

#[tokio::main]
async fn main() -> io::Result<()> {
    let addr: SocketAddr = env::var("SWORDMAN_BIND")
        .unwrap_or_else(|_| "127.0.0.1:8080".into())
        .parse()
        .map_err(|_| io::Error::other("invalid SWORDMAN_BIND"))?;
    let mut app = server::router();
    if let Some(root) = env::var_os("SWORDMAN_WEB_ROOT") {
        let root = std::path::PathBuf::from(root);
        if !root.join("online.html").is_file() {
            return Err(io::Error::other(
                "build the Web site before setting SWORDMAN_WEB_ROOT",
            ));
        }
        app = app.fallback_service(ServeDir::new(root));
    }
    let listener = TcpListener::bind(addr).await?;
    println!("SwordMan listening on {}", listener.local_addr()?);
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
}
