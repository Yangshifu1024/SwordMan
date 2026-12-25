use axum::serve::{Listener, ListenerExt};
use std::{env, io, net::SocketAddr};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> io::Result<()> {
    let addr: SocketAddr = env::var("SWORDMAN_BIND")
        .unwrap_or_else(|_| "127.0.0.1:8080".into())
        .parse()
        .map_err(|_| io::Error::other("invalid SWORDMAN_BIND"))?;
    let command = env::args().nth(1);
    let db = match env::var("DATABASE_URL") {
        Ok(url) => Some(
            server::connect(&url)
                .await
                .map_err(|_| io::Error::other("PostgreSQL connection or migration failed"))?,
        ),
        Err(env::VarError::NotPresent) if command.is_none() && addr.ip().is_loopback() => None,
        _ => {
            return Err(io::Error::other(
                "DATABASE_URL required for persistent or non-loopback servers",
            ));
        }
    };
    if let Some(command) = command {
        let db = db.as_ref().unwrap();
        match command.as_str() {
            "bootstrap-admin" => {
                let name = env::args().nth(2).ok_or_else(|| {
                    io::Error::other("bootstrap-admin USERNAME (password via stdin)")
                })?;
                let mut secret = String::new();
                io::stdin().read_line(&mut secret)?;
                server::bootstrap(db, name, secret.trim_end_matches(['\r', '\n']).to_owned())
                    .await
                    .map_err(io::Error::other)?;
            }
            "migrate" => (),
            _ => return Err(io::Error::other("unknown command")),
        }
        return Ok(());
    }
    let app = server::application(db);
    let listener = TcpListener::bind(addr).await?.tap_io(|socket| {
        // An acknowledgement or control frame should not wait for the next snapshot.
        if let Err(err) = socket.set_nodelay(true) {
            eprintln!("TCP_NODELAY: {err}");
        }
    });
    println!("SwordMan listening on {}", listener.local_addr()?);
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
}
