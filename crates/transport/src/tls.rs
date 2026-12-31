//! 只有显式回环地址允许本机开发明文。公网连接没有降级路径。
use std::{
    io::{self, Read, Write},
    net::{SocketAddr, TcpStream, ToSocketAddrs},
    sync::Arc,
    time::Duration,
};
pub use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::{
    self, ClientConfig, ClientConnection, ServerConfig, StreamOwned,
    pki_types::{CertificateDer, PrivateKeyDer, ServerName, pem::PemObject},
};
fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::aws_lc_rs::default_provider())
}
pub fn acceptor(chain: &str, key: &str) -> io::Result<TlsAcceptor> {
    let chain = CertificateDer::pem_file_iter(chain)
        .map_err(io::Error::other)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(io::Error::other)?;
    let key = PrivateKeyDer::from_pem_file(key).map_err(io::Error::other)?;
    let cfg = ServerConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(io::Error::other)?
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .map_err(io::Error::other)?;
    Ok(TlsAcceptor::from(Arc::new(cfg)))
}
pub fn endpoint(origin: &str) -> Option<(&str, u16, bool)> {
    if let Some(addr) = origin.strip_prefix("tcp://") {
        let socket: SocketAddr = addr.parse().ok()?;
        return (socket.ip().is_loopback() && socket.port() != 0).then(|| {
            (
                addr.rsplit_once(':').unwrap().0.trim_matches(['[', ']']),
                socket.port(),
                false,
            )
        });
    }
    let (host, port) = origin.strip_prefix("tls://")?.rsplit_once(':')?;
    let port = port.parse().ok()?;
    ServerName::try_from(host).ok()?;
    (port != 0).then_some((host, port, true))
}
pub enum Client {
    Loopback(TcpStream),
    Secure(Box<StreamOwned<ClientConnection, TcpStream>>),
}
impl Client {
    pub fn socket(&self) -> &TcpStream {
        match self {
            Self::Loopback(s) => s,
            Self::Secure(s) => &s.sock,
        }
    }
    pub fn connect(origin: &str) -> io::Result<Self> {
        let (host, port, tls) =
            endpoint(origin).ok_or_else(|| io::Error::other("无效服务器地址"))?;
        let wait = Duration::from_secs(5);
        let socket = (host, port)
            .to_socket_addrs()?
            .find_map(|addr| TcpStream::connect_timeout(&addr, wait).ok())
            .ok_or(io::ErrorKind::NotConnected)?;
        socket.set_read_timeout(Some(wait))?;
        socket.set_write_timeout(Some(wait))?;
        socket.set_nodelay(true)?;
        if !tls && socket.peer_addr()?.ip().is_loopback() {
            return Ok(Self::Loopback(socket));
        }
        let roots =
            rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let config = ClientConfig::builder_with_provider(provider())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(io::Error::other)?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let conn = ClientConnection::new(
            Arc::new(config),
            ServerName::try_from(host.to_owned()).map_err(io::Error::other)?,
        )
        .map_err(io::Error::other)?;
        Ok(Self::Secure(Box::new(StreamOwned::new(conn, socket))))
    }
}
impl Read for Client {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Loopback(s) => s.read(b),
            Self::Secure(s) => s.read(b),
        }
    }
}
impl Write for Client {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        match self {
            Self::Loopback(s) => s.write(b),
            Self::Secure(s) => s.write(b),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Loopback(s) => s.flush(),
            Self::Secure(s) => s.flush(),
        }
    }
}
