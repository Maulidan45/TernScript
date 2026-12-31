//! Optional Redis key/value driver. Only fixed RESP2 AUTH, GET, SET and EXISTS,
//! checked literal namespace and keys, localhost verified TLS, absolute IO deadlines.
#[cfg(unix)]
mod private;
#[cfg(windows)]
mod private {
    pub(super) fn read_private_file(
        path: &std::path::Path,
        max: usize,
    ) -> std::io::Result<zeroize::Zeroizing<Vec<u8>>> {
        tern_win_private::read_private_file(path, max).map(zeroize::Zeroizing::new)
    }
}
use rustls::{pki_types::ServerName, ClientConfig, ClientConnection, RootCertStore, StreamOwned};
#[cfg(test)]
use std::io::Cursor;
use std::{
    cell::RefCell,
    ffi::{c_char, CStr},
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};
use tern_pem_policy as pem_policy;
const TIME: Duration = Duration::from_secs(3);
const CONFIG: &str = "Redis configuration or permission denied";
const CONNECTION: &str = "Redis TLS connection or authentication failed";
const RESPONSE: &str = "Redis operation failed or returned an invalid integer response";
const MISSING: &str = "Redis key missing; check db.redis_exists first";
type R<T> = Result<T, &'static str>;
fn stop(message: &str) -> ! {
    eprintln!("TERN-R0303: {message}");
    std::process::exit(72)
}
fn valid_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 64
        && n.as_bytes()[0].is_ascii_alphabetic()
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}
fn env(key: &str) -> R<String> {
    std::env::var(key).map_err(|_| CONFIG)
}
fn remain(end: Instant) -> io::Result<Duration> {
    end.checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
        .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "Redis deadline"))
}
struct TimedSocket {
    sock: TcpStream,
    end: Instant,
}
impl Read for TimedSocket {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            self.sock.set_read_timeout(Some(remain(self.end)?))?;
            match self.sock.read(buf) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                x => return x,
            }
        }
    }
}
impl Write for TimedSocket {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        loop {
            self.sock.set_write_timeout(Some(remain(self.end)?))?;
            match self.sock.write(buf) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                x => return x,
            }
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        remain(self.end)?;
        self.sock.flush()
    }
}
struct Redis {
    profile: String,
    stream: StreamOwned<ClientConnection, TimedSocket>,
}
thread_local! {static CLIENT:RefCell<Option<Redis>>=const{RefCell::new(None)};}
// Fixed tiny RESP2 command builder. All parameters are length framed,
// including the operator credential; no line-oriented interpolation.
fn command(parts: &[&[u8]]) -> R<zeroize::Zeroizing<Vec<u8>>> {
    if parts.is_empty() || parts.len() > 3 || parts.iter().any(|p| p.len() > 1024) {
        return Err(RESPONSE);
    }
    let mut buf = zeroize::Zeroizing::new(Vec::with_capacity(3200));
    buf.extend_from_slice(format!("*{}\r\n", parts.len()).as_bytes());
    for p in parts {
        buf.extend_from_slice(format!("${}\r\n", p.len()).as_bytes());
        buf.extend_from_slice(p);
        buf.extend_from_slice(b"\r\n");
    }
    Ok(buf)
}
fn line(r: &mut impl Read) -> R<Vec<u8>> {
    let mut buf = Vec::with_capacity(32);
    loop {
        let mut b = [0u8];
        r.read_exact(&mut b).map_err(|_| RESPONSE)?;
        match b[0] {
            b'\r' => {
                r.read_exact(&mut b).map_err(|_| RESPONSE)?;
                return if b[0] == b'\n' {
                    Ok(buf)
                } else {
                    Err(RESPONSE)
                };
            }
            b'\n' => return Err(RESPONSE),
            _ if buf.len() >= 32 => return Err(RESPONSE),
            v => buf.push(v),
        }
    }
}
fn parse_int(text: &[u8]) -> R<i64> {
    if text.is_empty() || text.len() > 20 {
        return Err(RESPONSE);
    }
    let text = std::str::from_utf8(text).map_err(|_| RESPONSE)?;
    let n = text.parse::<i64>().map_err(|_| RESPONSE)?;
    if n.to_string() != text {
        return Err(RESPONSE);
    }
    Ok(n)
}
fn bulk_int(r: &mut impl Read) -> R<i64> {
    let hdr = line(r)?;
    let len = parse_int(hdr.strip_prefix(b"$").ok_or(RESPONSE)?)?;
    if len == -1 {
        return Err(MISSING);
    }
    if !(1..=20).contains(&len) {
        return Err(RESPONSE);
    }
    let mut bytes = [0u8; 22];
    let len = len as usize;
    r.read_exact(&mut bytes[..len + 2]).map_err(|_| RESPONSE)?;
    if &bytes[len..len + 2] != b"\r\n" {
        return Err(RESPONSE);
    }
    parse_int(&bytes[..len])
}
fn exact_ok(r: &mut impl Read) -> R<i64> {
    if line(r)? == b"+OK" {
        Ok(1)
    } else {
        Err(RESPONSE)
    }
}
fn exists(r: &mut impl Read) -> R<i64> {
    match line(r)?.as_slice() {
        b":0" => Ok(0),
        b":1" => Ok(1),
        _ => Err(RESPONSE),
    }
}
fn connect(profile: &str) -> R<Redis> {
    if !valid_name(profile)
        || env("TERN_ALLOW_REDIS")? != profile
        || std::env::vars_os().any(|(k, _)| k.as_encoded_bytes().starts_with(b"REDIS"))
    {
        return Err(CONFIG);
    }
    let port = env("TERN_REDIS_PORT")?;
    let port = port
        .parse::<u16>()
        .ok()
        .filter(|v| *v >= 1024 && v.to_string() == port)
        .ok_or(CONFIG)?;
    let user = env("TERN_REDIS_USER")?;
    if !valid_name(&user) || user == "default" {
        return Err(CONFIG);
    }
    let pw = env("TERN_REDIS_PASSWORD_FILE")?;
    let ca = env("TERN_REDIS_CA_FILE")?;
    if pw.len() > 4096 || ca.len() > 4096 {
        return Err(CONFIG);
    }
    let mut secret = private::read_private_file(Path::new(&pw), 1025).map_err(|_| CONFIG)?;
    if secret.last() == Some(&b'\n') {
        secret.pop();
    }
    if secret.is_empty() || secret.len() > 1024 || secret.iter().any(|b| !(0x21..=0x7e).contains(b))
    {
        return Err(CONFIG);
    }
    let cert = private::read_private_file(Path::new(&ca), 65536).map_err(|_| CONFIG)?;
    let mut roots = RootCertStore::empty();
    for der in pem_policy::certificates(&cert, 8).map_err(|_| CONFIG)? {
        roots.add(der).map_err(|_| CONFIG)?;
    }
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let mut config = ClientConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
        .map_err(|_| CONFIG)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    config.resumption = rustls::client::Resumption::disabled();
    config.enable_early_data = false;
    let end = Instant::now() + TIME;
    let sock = TcpStream::connect_timeout(
        &SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
        remain(end).map_err(|_| CONNECTION)?,
    )
    .map_err(|_| CONNECTION)?;
    sock.set_nodelay(true).map_err(|_| CONNECTION)?;
    let mut timed = TimedSocket { sock, end };
    let mut conn = ClientConnection::new(
        Arc::new(config),
        ServerName::try_from("localhost").map_err(|_| CONFIG)?,
    )
    .map_err(|_| CONNECTION)?;
    conn.set_buffer_limit(Some(64 * 1024));
    conn.complete_io(&mut timed).map_err(|_| CONNECTION)?;
    if conn.is_handshaking() {
        return Err(CONNECTION);
    }
    remain(end).map_err(|_| CONNECTION)?;
    let mut stream = StreamOwned::new(conn, timed);
    let auth = command(&[b"AUTH", user.as_bytes(), &secret]).map_err(|_| CONNECTION)?;
    drop(secret);
    stream.write_all(&auth).map_err(|_| CONNECTION)?;
    stream.flush().map_err(|_| CONNECTION)?;
    drop(auth);
    exact_ok(&mut stream).map_err(|_| CONNECTION)?;
    remain(end).map_err(|_| CONNECTION)?;
    Ok(Redis {
        profile: profile.to_owned(),
        stream,
    })
}
fn operate(key: &str, op: &str, value: i64) -> i64 {
    let out = CLIENT.with(|slot| {
        let mut slot = slot.borrow_mut();
        let result = (|| {
            let r = slot.as_mut().ok_or("call db.redis_open first")?;
            if !valid_name(key) {
                return Err(CONFIG);
            }
            let key = format!("{}:{key}", r.profile);
            let v = value.to_string();
            let cmd = match op {
                "SET" => command(&[b"SET", key.as_bytes(), v.as_bytes()]),
                "GET" => command(&[b"GET", key.as_bytes()]),
                "EXISTS" => command(&[b"EXISTS", key.as_bytes()]),
                _ => Err(RESPONSE),
            }?;
            let end = Instant::now() + TIME;
            r.stream.sock.end = end;
            r.stream.write_all(&cmd).map_err(|_| RESPONSE)?;
            r.stream.flush().map_err(|_| RESPONSE)?;
            let value = match op {
                "SET" => exact_ok(&mut r.stream),
                "GET" => bulk_int(&mut r.stream),
                "EXISTS" => exists(&mut r.stream),
                _ => Err(RESPONSE),
            }?;
            remain(end).map_err(|_| RESPONSE)?;
            Ok(value)
        })();
        if result.is_err() {
            slot.take();
        }
        result
    });
    out.unwrap_or_else(|e| stop(e))
}
/// Compiler-provided C string; validate the literal again at runtime.
unsafe fn name<'a>(p: *const c_char) -> &'a str {
    if p.is_null() {
        stop(CONFIG)
    }
    let n = unsafe { CStr::from_ptr(p) }
        .to_str()
        .unwrap_or_else(|_| stop(CONFIG));
    if !valid_name(n) {
        stop(CONFIG)
    }
    n
}
/// # Safety
/// Valid compiler-provided NUL-terminated static profile string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_redis_open(profile: *const c_char) -> i64 {
    let profile = unsafe { name(profile) };
    CLIENT.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_some() {
            stop("Redis connection already open")
        }
        *slot = Some(connect(profile).unwrap_or_else(|e| stop(e)));
    });
    0
}
/// # Safety
/// Valid compiler-provided NUL-terminated static key string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_redis_set_int(key: *const c_char, v: i64) -> i64 {
    operate(unsafe { name(key) }, "SET", v)
}
/// # Safety
/// Valid compiler-provided NUL-terminated static key string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_redis_get_int(key: *const c_char) -> i64 {
    operate(unsafe { name(key) }, "GET", 0)
}
/// # Safety
/// Valid compiler-provided NUL-terminated static key string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_redis_exists(key: *const c_char) -> i64 {
    operate(unsafe { name(key) }, "EXISTS", 0)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames() {
        assert_eq!(
            &**command(&[b"AUTH", b"user", b"x\r\n"]).unwrap(),
            b"*3\r\n$4\r\nAUTH\r\n$4\r\nuser\r\n$3\r\nx\r\n\r\n"
        );
        assert_eq!(
            bulk_int(&mut Cursor::new(b"$20\r\n-9223372036854775808\r\n")),
            Ok(i64::MIN)
        );
        assert_eq!(bulk_int(&mut Cursor::new(b"$-1\r\n")), Err(MISSING));
        for b in [
            b"$999999999999\r\n".as_slice(),
            b"$2\r\n01\r\n",
            b"$1\r\n1xx",
            b":1\r\n",
            b"$2\r\n+1\r\n",
            b"$0\r\n\r\n",
            b"$5\r\nabc",
            b"$1\n",
            b"$-2\r\n",
        ] {
            assert!(bulk_int(&mut Cursor::new(b)).is_err(), "{b:?}");
        }
        assert_eq!(exists(&mut Cursor::new(b":1\r\n")), Ok(1));
        assert_eq!(exists(&mut Cursor::new(b":0\r\n")), Ok(0));
        assert!(exists(&mut Cursor::new(b":2\r\n")).is_err());
        assert!(line(&mut Cursor::new([b'x'; 64])).is_err());
        assert!(exact_ok(&mut Cursor::new(b"-ERR secret\r\n")).is_err());
    }
}
