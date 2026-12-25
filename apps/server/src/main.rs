use axum::serve::{Listener, ListenerExt};
use std::{
    env,
    io::{self, Read, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream},
    time::Duration,
};
use tokio::net::TcpListener;

fn probe(bind: SocketAddr) -> io::Result<()> {
    let ip = match bind.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(ip) if ip.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
        ip => ip,
    };
    let target = SocketAddr::new(ip, bind.port());
    let mut stream = TcpStream::connect_timeout(&target, Duration::from_secs(2))?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    stream.write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut response = [0_u8; 64];
    let n = stream.read(&mut response)?;
    let head = std::str::from_utf8(&response[..n]).unwrap_or("");
    if head.starts_with("HTTP/1.1 200 ") || head.starts_with("HTTP/1.0 200 ") {
        Ok(())
    } else {
        Err(io::Error::other("healthcheck failed"))
    }
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("install SIGTERM handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => (),
            _ = terminate.recv() => (),
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

#[tokio::main]
async fn main() -> io::Result<()> {
    let addr: SocketAddr = env::var("SWORDMAN_BIND")
        .unwrap_or_else(|_| "127.0.0.1:8080".into())
        .parse()
        .map_err(|_| io::Error::other("invalid SWORDMAN_BIND"))?;
    let command = env::args().nth(1);
    if command.as_deref() == Some("healthcheck") {
        return probe(addr);
    }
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
    let admin_path = server::admin_path_from_env().map_err(io::Error::other)?;
    let (app, shutdown) = server::service_with_admin_path(db, &admin_path);
    let listener = TcpListener::bind(addr).await?.tap_io(|socket| {
        // An acknowledgement or control frame should not wait for the next snapshot.
        if let Err(err) = socket.set_nodelay(true) {
            eprintln!("TCP_NODELAY: {err}");
        }
    });
    println!("SwordMan listening on {}", listener.local_addr()?);
    let stop = shutdown.stopper();
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            let _ = stop.send(true);
        })
        .await?;
    shutdown.drain().await;
    Ok(())
}
