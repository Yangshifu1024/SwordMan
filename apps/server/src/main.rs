use std::{
    env, io,
    net::{Ipv4Addr, SocketAddr},
    time::Duration,
};
use tokio::net::TcpListener;
fn tls() -> io::Result<Option<transport::tls::TlsAcceptor>> {
    match (
        env::var("SWORDMAN_TLS_CERT").ok().filter(|s| !s.is_empty()),
        env::var("SWORDMAN_TLS_KEY").ok().filter(|s| !s.is_empty()),
    ) {
        (None, None) => Ok(None),
        (Some(chain), Some(key)) => transport::tls::acceptor(&chain, &key).map(Some),
        _ => Err(io::Error::other("必须同时设置 TLS 证书与私钥")),
    }
}
async fn probe(addr: SocketAddr) -> io::Result<()> {
    let mut socket = tokio::net::TcpStream::connect(addr).await?;
    transport::Frame::new(transport::HEALTH, 1, &())?
        .send(&mut socket)
        .await?;
    let r = transport::Frame::read(&mut socket, 4096).await?;
    if r.kind == transport::RESULT && r.id == 1 && r.value()?["healthy"] == true {
        Ok(())
    } else {
        Err(io::Error::other("服务未就绪"))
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
        .unwrap_or_else(|_| "127.0.0.1:12306".into())
        .parse()
        .map_err(|_| io::Error::other("invalid SWORDMAN_BIND"))?;
    let admin_port: u16 = env::var("SWORDMAN_ADMIN_PORT")
        .unwrap_or_else(|_| "12345".into())
        .parse()
        .map_err(io::Error::other)?;
    if admin_port == 0 || admin_port == addr.port() {
        return Err(io::Error::other("管理端口须独立且非零"));
    }
    let admin = SocketAddr::from((Ipv4Addr::LOCALHOST, admin_port));
    let command = env::args().nth(1);
    if command.as_deref() == Some("healthcheck") {
        return tokio::time::timeout(Duration::from_secs(2), probe(admin)).await?;
    }
    let db = match env::var("DATABASE_URL") {
        Ok(url) => Some(
            server::connect(&url)
                .await
                .map_err(|_| io::Error::other("MySQL connection or migration failed"))?,
        ),
        Err(env::VarError::NotPresent) if command.is_none() && addr.ip().is_loopback() => None,
        _ => {
            return Err(io::Error::other(
                "DATABASE_URL required for persistent or non-loopback servers",
            ));
        }
    };
    if let Some(command) = command {
        return if command == "migrate" {
            Ok(())
        } else {
            Err(io::Error::other("可用命令 migrate、healthcheck"))
        };
    }
    let (tx, rx) = tokio::sync::watch::channel(tls()?);
    if tx.borrow().is_some() {
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(3600)).await;
                match tls() {
                    Ok(Some(next)) => {
                        if tx.send(Some(next)).is_err() {
                            break;
                        }
                    }
                    _ => eprintln!("证书重载失败，继续使用现有证书"),
                }
            }
        });
    }
    let player = TcpListener::bind(addr).await?;
    let operator = TcpListener::bind(admin).await?;
    let (service, shutdown) = server::service(db);
    println!("SwordMan TCP {addr} · 管理 {admin}");
    let result = tokio::select! {
        result=service.serve(player,operator,rx)=>result,
        _=shutdown_signal()=>Ok(()),
    };
    let restart = shutdown.restarting();
    shutdown.drain().await;
    if restart {
        std::process::exit(75);
    }
    result
}
