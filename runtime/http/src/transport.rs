//! Shared bounded socket transport. TLS is entirely Rustls/ring, never custom crypto.
//! Every raw socket IO recomputes remaining absolute deadline, including any
//! internal TLS read/write loop. No plaintext fallback after TLS failure.
use super::auth::read_private_file;
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use std::{
    io::{self, Read, Write},
    net::TcpStream,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};
use tern_pem_policy as pem_policy;
const HANDSHAKE: Duration = Duration::from_secs(3);
const MAX_CERT: usize = 128 * 1024;
const MAX_KEY: usize = 16 * 1024;
fn invalid() -> io::Error {
    io::Error::other("invalid TLS configuration")
}
fn remain(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
        .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "transport deadline"))
}
pub(super) fn tls_config() -> io::Result<Arc<ServerConfig>> {
    let cert_path = std::env::var_os("TERN_HTTP_TLS_CERT_FILE").ok_or_else(invalid)?;
    let key_path = std::env::var_os("TERN_HTTP_TLS_KEY_FILE").ok_or_else(invalid)?;
    let cert_bytes = read_private_file(Path::new(&cert_path), MAX_CERT)?;
    let key_bytes = zeroize::Zeroizing::new(read_private_file(Path::new(&key_path), MAX_KEY)?);
    let certs = pem_policy::certificates(&cert_bytes, 8).map_err(|_| invalid())?;
    let key = pem_policy::private_key(&key_bytes).map_err(|_| invalid())?;
    // This explicit classic TLS provider is the maintained ring backend.
    // It is deprecated for lacking post-quantum algorithms, not a claim of PQ support.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let mut config = ServerConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
        .map_err(|_| invalid())?
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(|_| invalid())?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    config.send_tls13_tickets = 0;
    config.max_early_data_size = 0;
    config.session_storage = Arc::new(rustls::server::NoServerSessionStorage {});
    Ok(Arc::new(config))
}
pub(super) struct TimedSocket {
    socket: TcpStream,
    deadline: Instant,
}
impl Read for TimedSocket {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            self.socket.set_read_timeout(Some(remain(self.deadline)?))?;
            match self.socket.read(buf) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                result => return result,
            }
        }
    }
}
impl Write for TimedSocket {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        loop {
            self.socket
                .set_write_timeout(Some(remain(self.deadline)?))?;
            match self.socket.write(buf) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                result => return result,
            }
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        loop {
            remain(self.deadline)?;
            match self.socket.flush() {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                result => return result,
            }
        }
    }
}
pub(super) enum Transport {
    Plain(TimedSocket),
    Tls(Box<StreamOwned<ServerConnection, TimedSocket>>),
}
impl Transport {
    pub(super) fn connect(socket: TcpStream, tls: Option<&Arc<ServerConfig>>) -> io::Result<Self> {
        let deadline = Instant::now() + HANDSHAKE;
        let mut timed = TimedSocket { socket, deadline };
        let Some(config) = tls else {
            return Ok(Self::Plain(timed));
        };
        let mut conn = ServerConnection::new(config.clone()).map_err(|_| invalid())?;
        conn.set_buffer_limit(Some(64 * 1024));
        conn.complete_io(&mut timed)?;
        remain(deadline)?;
        if conn.is_handshaking() {
            return Err(invalid());
        }
        Ok(Self::Tls(Box::new(StreamOwned::new(conn, timed))))
    }
    pub(super) fn deadline(&mut self, deadline: Instant) {
        match self {
            Self::Plain(s) => s.deadline = deadline,
            Self::Tls(s) => s.sock.deadline = deadline,
        }
    }
    pub(super) fn finish(&mut self) -> io::Result<()> {
        if let Self::Tls(s) = self {
            s.conn.send_close_notify();
        }
        self.flush()
    }
}
impl Read for Transport {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.read(buf),
            Self::Tls(s) => s.read(buf),
        }
    }
}
impl Write for Transport {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.write(buf),
            Self::Tls(s) => s.write(buf),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Plain(s) => s.flush(),
            Self::Tls(s) => s.flush(),
        }
    }
}
