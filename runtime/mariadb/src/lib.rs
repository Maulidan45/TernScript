//! MariaDB Connector/C 3.4.10, Linux x86-64 only; lazy system library,
//! nonblocking start/cont polling deadlines, strict TLS and prepared scalar queries/commands.
#[cfg(unix)]
mod private;
#[cfg(windows)]
#[path = "private_windows.rs"]
mod private;
use private::{env, identifier, private_file};
use rustls::{
    client::{danger::ServerCertVerifier, WebPkiServerVerifier},
    pki_types::{CertificateDer, ServerName, UnixTime},
    RootCertStore,
};
use sha2::{Digest, Sha256};
#[cfg(unix)]
use std::os::{fd::AsRawFd, unix::ffi::OsStrExt};
use std::{
    cell::RefCell,
    ffi::{c_char, c_int, c_uint, c_ulong, c_void, CStr, CString},
    io::{Read, Seek, SeekFrom},
    ptr,
    time::{Duration, Instant},
};
use std::{fs::File, sync::Arc};
use tern_pem_policy as pem_policy;
#[cfg(windows)]
use windows_sys::Win32::Networking::WinSock as ws;
#[cfg(unix)]
type Socket = c_int;
#[cfg(windows)]
type Socket = u64;
type P = *mut c_void;
type S = *const c_char;
type R<T> = Result<T, &'static str>;
const BAD: &str = "MariaDB configuration or permission denied";
const CONNECT: &str = "MariaDB connection failed (check service, TLS and credentials)";
const QUERY: &str = "MariaDB prepared query or command failed or returned an invalid result";
const ABI: &str = "MariaDB Connector/C 3.4.10 x86-64 required";
const TIME: Duration = Duration::from_secs(3);
// MySQL can report an interrupted SLEEP() as a successful scalar (1).
// End all prepared operations before its 2500ms server timer, so a
// timer-interrupted result cannot be treated as an ordinary success.
const MYSQL_PREPARED_TIME: Duration = Duration::from_millis(2250);
fn stop(message: &str) -> ! {
    eprintln!("TERN-R0304: {message}");
    std::process::exit(72)
}
#[cfg(unix)]
struct Library(P);
#[cfg(unix)]
impl Drop for Library {
    fn drop(&mut self) {
        unsafe { libc::dlclose(self.0) };
    }
}
#[cfg(windows)]
struct Library {
    driver: tern_win_private::PrivateLibrary,
    _auth_plugin: Option<tern_win_private::PrivateLibrary>,
}
impl Library {
    fn load(engine: Engine) -> R<Self> {
        #[cfg(unix)]
        {
            let _ = engine;
            let p = unsafe {
                libc::dlopen(
                    c"libmariadb.so.3".as_ptr(),
                    libc::RTLD_NOW | libc::RTLD_LOCAL,
                )
            };
            if p.is_null() {
                Err(ABI)
            } else {
                Ok(Self(p))
            }
        }
        #[cfg(windows)]
        {
            let p = env("TERN_MARIA_DLL")?;
            let path = std::path::Path::new(&p);
            let driver =
                tern_win_private::PrivateLibrary::open(path, "libmariadb.dll").map_err(|_| ABI)?;
            let auth = if engine == Engine::MySql84 {
                let plugin = path.parent().ok_or(ABI)?.join("caching_sha2_password.dll");
                // Preload only the explicitly pinned plugin using restricted
                // DLL search, then the native driver resolves the same module.
                Some(
                    tern_win_private::PrivateLibrary::open(&plugin, "caching_sha2_password.dll")
                        .map_err(|_| ABI)?,
                )
            } else {
                None
            };
            Ok(Self {
                driver,
                _auth_plugin: auth,
            })
        }
    }
    unsafe fn symbol(&self, name: &CStr) -> P {
        #[cfg(unix)]
        {
            unsafe { libc::dlsym(self.0, name.as_ptr()) }
        }
        #[cfg(windows)]
        {
            unsafe { self.driver.symbol(name) }
        }
    }
}
macro_rules! api{
 ($($name:ident:$t:ty),* $(,)?)=>{
 #[allow(non_snake_case)]
 struct Api{$($name:$t,)* _library:Library}
 impl Api{
 #[allow(non_snake_case)]
 fn load(engine:Engine)->R<Self>{
  // SAFETY: fixed operator-provided system soname; check every typed symbol.
  unsafe{
   let lib=Library::load(engine)?;
   $(let name=CStr::from_bytes_with_nul(concat!(stringify!($name),"\0").as_bytes()).map_err(|_|ABI)?;
   let $name=lib.symbol(name);
   if $name.is_null(){return Err(ABI)}
   let $name=std::mem::transmute::<P,$t>($name);)*
   let api=Self{$($name,)* _library:lib};
   if (api.mysql_get_client_version)()!=30410{return Err(ABI)}
   Ok(api)
  }
 }
 }
 }
}
api! {
 mysql_get_client_version:unsafe extern "C" fn()->c_ulong,
 mysql_init:unsafe extern "C" fn(P)->P,
 mysql_close:unsafe extern "C" fn(P),
 mysql_options:unsafe extern "C" fn(P,c_int,*const c_void)->c_int,
 mysql_real_connect_start:unsafe extern "C" fn(*mut P,P,S,S,S,S,c_uint,S,c_ulong)->c_int,
 mysql_real_connect_cont:unsafe extern "C" fn(*mut P,P,c_int)->c_int,
 mysql_get_socket:unsafe extern "C" fn(P)->Socket,
 mysql_get_timeout_value_ms:unsafe extern "C" fn(P)->c_uint,
 mysql_get_ssl_cipher:unsafe extern "C" fn(P)->S,
 mysql_get_server_info:unsafe extern "C" fn(P)->S,
 mariadb_get_info:unsafe extern "C" fn(P,c_int,*mut c_void)->c_char,
 mysql_field_count:unsafe extern "C" fn(P)->c_uint,
 mysql_real_query_start:unsafe extern "C" fn(*mut c_int,P,S,c_ulong)->c_int,
 mysql_real_query_cont:unsafe extern "C" fn(*mut c_int,P,c_int)->c_int,
 mysql_num_fields:unsafe extern "C" fn(P)->c_uint,
 mysql_fetch_field_direct:unsafe extern "C" fn(P,c_uint)->P,
 mysql_free_result:unsafe extern "C" fn(P),
 mysql_more_results:unsafe extern "C" fn(P)->c_char,
 mysql_stmt_init:unsafe extern "C" fn(P)->P,
 mysql_stmt_prepare_start:unsafe extern "C" fn(*mut c_int,P,S,c_ulong)->c_int,
 mysql_stmt_prepare_cont:unsafe extern "C" fn(*mut c_int,P,c_int)->c_int,
 mysql_stmt_param_count:unsafe extern "C" fn(P)->c_ulong,
 mysql_stmt_field_count:unsafe extern "C" fn(P)->c_uint,
 mysql_stmt_bind_param:unsafe extern "C" fn(P,*mut Bind)->c_char,
 mysql_stmt_bind_result:unsafe extern "C" fn(P,*mut Bind)->c_char,
 mysql_stmt_execute_start:unsafe extern "C" fn(*mut c_int,P)->c_int,
 mysql_stmt_execute_cont:unsafe extern "C" fn(*mut c_int,P,c_int)->c_int,
 mysql_stmt_fetch_start:unsafe extern "C" fn(*mut c_int,P)->c_int,
 mysql_stmt_fetch_cont:unsafe extern "C" fn(*mut c_int,P,c_int)->c_int,
 mysql_stmt_close_start:unsafe extern "C" fn(*mut c_char,P)->c_int,
 mysql_stmt_close_cont:unsafe extern "C" fn(*mut c_char,P,c_int)->c_int,
 mysql_stmt_result_metadata:unsafe extern "C" fn(P)->P,
 mysql_stmt_more_results:unsafe extern "C" fn(P)->c_char,
 mysql_stmt_affected_rows:unsafe extern "C" fn(P)->u64,

}
struct Conn {
    api: Api,
    p: P,
    name: String,
    engine: Engine,
}
impl Drop for Conn {
    fn drop(&mut self) {
        // Only fully successful idle connections reach normal destruction. Shut down
        // the socket first so mysql_close cannot wait for a peer on process teardown.
        unsafe {
            let fd = (self.api.mysql_get_socket)(self.p);
            #[cfg(unix)]
            if fd >= 0 {
                libc::shutdown(fd, libc::SHUT_RDWR);
            }
            #[cfg(windows)]
            if fd != u64::MAX {
                ws::shutdown(fd as usize, ws::SD_BOTH);
            }
            (self.api.mysql_close)(self.p);
        }
    }
}
thread_local! {static CONN:RefCell<Option<Conn>>=const{RefCell::new(None)};}
// Values independently checked against official Debian 11.8.9 headers,
// Connector/C 3.4.10 amd64. The version is required above; no ABIs guessed.
const WAIT_READ: c_int = 1;
const WAIT_WRITE: c_int = 2;
const WAIT_EXCEPT: c_int = 4;
const WAIT_TIMEOUT: c_int = 8;
#[cfg(unix)]
fn wait(c: &Conn, status: c_int, end: Instant, error: &'static str) -> R<c_int> {
    if status <= 0 || status & !(WAIT_READ | WAIT_WRITE | WAIT_EXCEPT | WAIT_TIMEOUT) != 0 {
        return Err(error);
    }
    let timeout = if status & WAIT_TIMEOUT != 0 {
        Some(Duration::from_millis(u64::from(unsafe {
            (c.api.mysql_get_timeout_value_ms)(c.p)
        })))
    } else {
        None
    };
    let timeout_end = timeout.map(|d| Instant::now() + d);
    loop {
        let now = Instant::now();
        if now >= end {
            return Err(error);
        }
        if timeout_end.is_some_and(|t| now >= t) {
            return Ok(WAIT_TIMEOUT);
        }
        let deadline = timeout_end.map_or(end, |t| t.min(end));
        let millis = deadline
            .saturating_duration_since(now)
            .as_millis()
            .clamp(1, 3000) as c_int;
        let fd = unsafe { (c.api.mysql_get_socket)(c.p) };
        let events = (if status & WAIT_READ != 0 {
            libc::POLLIN
        } else {
            0
        }) | (if status & WAIT_WRITE != 0 {
            libc::POLLOUT
        } else {
            0
        }) | (if status & WAIT_EXCEPT != 0 {
            libc::POLLPRI
        } else {
            0
        });
        if events != 0 && fd < 0 {
            return Err(error);
        }
        let mut p = libc::pollfd {
            fd: if events == 0 { -1 } else { fd },
            events,
            revents: 0,
        };
        let n = unsafe { libc::poll(&mut p, 1, millis) };
        if n < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
            continue;
        }
        if n < 0 || p.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
            return Err(error);
        }
        if Instant::now() >= end {
            return Err(error);
        }
        if n == 0 {
            continue;
        }
        let mut ready = 0;
        if p.revents & libc::POLLIN != 0 {
            ready |= WAIT_READ
        }
        if p.revents & libc::POLLOUT != 0 {
            ready |= WAIT_WRITE
        }
        if p.revents & libc::POLLPRI != 0 {
            ready |= WAIT_EXCEPT
        }
        let ready = ready & status;
        if ready == 0 {
            return Err(error);
        }
        return Ok(ready);
    }
}
#[cfg(windows)]
fn wait(c: &Conn, status: c_int, end: Instant, error: &'static str) -> R<c_int> {
    if status <= 0 || status & !(WAIT_READ | WAIT_WRITE | WAIT_EXCEPT | WAIT_TIMEOUT) != 0 {
        return Err(error);
    }
    let timeout_end = if status & WAIT_TIMEOUT != 0 {
        Some(
            Instant::now()
                + Duration::from_millis(u64::from(unsafe {
                    (c.api.mysql_get_timeout_value_ms)(c.p)
                })),
        )
    } else {
        None
    };
    loop {
        let now = Instant::now();
        if now >= end {
            return Err(error);
        }
        if timeout_end.is_some_and(|t| now >= t) {
            return Ok(WAIT_TIMEOUT);
        }
        let millis = timeout_end
            .map_or(end, |t| t.min(end))
            .saturating_duration_since(now)
            .as_millis()
            .clamp(1, 3000) as i32;
        if status & (WAIT_READ | WAIT_WRITE | WAIT_EXCEPT) == 0 {
            std::thread::sleep(Duration::from_millis(millis as u64));
            continue;
        }
        let fd = unsafe { (c.api.mysql_get_socket)(c.p) };
        if fd == u64::MAX {
            return Err(error);
        }
        fn set(fd: usize, enabled: bool) -> ws::FD_SET {
            let mut s = ws::FD_SET {
                fd_count: u32::from(enabled),
                fd_array: [0; 64],
            };
            if enabled {
                s.fd_array[0] = fd;
            }
            s
        }
        let mut reads = set(fd as usize, status & WAIT_READ != 0);
        let mut writes = set(fd as usize, status & WAIT_WRITE != 0);
        let mut except = set(fd as usize, status & WAIT_EXCEPT != 0);
        let time = ws::TIMEVAL {
            tv_sec: millis / 1000,
            tv_usec: (millis % 1000) * 1000,
        };
        // Winsock WSAPoll does not support POLLPRI; select uses its native
        // exception set and SOCKET is an unsigned pointer-sized value.
        let n = unsafe { ws::select(0, &mut reads, &mut writes, &mut except, &time) };
        if n < 0 && unsafe { ws::WSAGetLastError() } == ws::WSAEINTR {
            continue;
        }
        if n < 0 || Instant::now() >= end {
            return Err(error);
        }
        if n == 0 {
            continue;
        }
        let ready = (if reads.fd_count != 0 { WAIT_READ } else { 0 })
            | (if writes.fd_count != 0 { WAIT_WRITE } else { 0 })
            | (if except.fd_count != 0 { WAIT_EXCEPT } else { 0 });
        let ready = ready & status;
        if ready == 0 {
            return Err(error);
        }
        return Ok(ready);
    }
}
fn drive(
    c: &Conn,
    mut status: c_int,
    end: Instant,
    error: &'static str,
    mut cont: impl FnMut(c_int) -> c_int,
) -> R<()> {
    while status != 0 {
        status = cont(wait(c, status, end, error)?);
    }
    if Instant::now() >= end {
        Err(error)
    } else {
        Ok(())
    }
}
// Connector/C 3.4's certificate/password fallback can accept a mismatched
// hostname. Independently verify the expected peer certificate against the
// operator CA + literal IP, then require its exact SHA-256 fingerprint on
// the live connection AND a zero Connector/C TLS-verification status.
fn read_certs(f: &mut File) -> R<Vec<CertificateDer<'static>>> {
    let expected = f.metadata().map_err(|_| BAD)?.len();
    let mut bytes = Vec::with_capacity(65537);
    f.take(65537).read_to_end(&mut bytes).map_err(|_| BAD)?;
    if bytes.len() as u64 != expected || bytes.len() > 65536 {
        return Err(BAD);
    }
    f.seek(SeekFrom::Start(0)).map_err(|_| BAD)?;
    pem_policy::certificates(&bytes, 8).map_err(|_| BAD)
}
fn verified_fingerprint(ca: &mut File, leaf: &mut File) -> R<CString> {
    let mut roots = RootCertStore::empty();
    for cert in read_certs(ca)? {
        roots.add(cert).map_err(|_| BAD)?;
    }
    let certs = read_certs(leaf)?;
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let verifier = WebPkiServerVerifier::builder_with_provider(Arc::new(roots), Arc::new(provider))
        .build()
        .map_err(|_| BAD)?;
    let ip = ServerName::try_from("127.0.0.1").map_err(|_| BAD)?;
    verifier
        .verify_server_cert(&certs[0], &certs[1..], &ip, &[], UnixTime::now())
        .map_err(|_| CONNECT)?;
    Ok(CString::new(format!("{:x}", Sha256::digest(&certs[0]))).unwrap())
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Engine {
    MariaDb,
    MySql84,
}
fn configured_engine() -> R<Engine> {
    match std::env::var("TERN_MARIA_ENGINE").as_deref() {
        Ok("mariadb") | Err(std::env::VarError::NotPresent) => Ok(Engine::MariaDb),
        Ok("mysql") => Ok(Engine::MySql84),
        _ => Err(BAD),
    }
}
fn connect(name: &str) -> R<Conn> {
    let engine = configured_engine()?;
    if !cfg!(all(
        any(target_os = "linux", windows),
        target_arch = "x86_64"
    )) || !identifier(name)
        || env("TERN_ALLOW_MARIA")? != name
        || std::env::vars_os().any(|(k, _)| {
            #[cfg(unix)]
            {
                k.as_bytes().starts_with(b"MYSQL") || k.as_bytes().starts_with(b"MARIADB")
            }
            #[cfg(windows)]
            {
                let k = k.as_encoded_bytes();
                k.get(..5).is_some_and(|s| s.eq_ignore_ascii_case(b"MYSQL"))
                    || k.get(..7)
                        .is_some_and(|s| s.eq_ignore_ascii_case(b"MARIADB"))
            }
        })
    {
        return Err(BAD);
    }
    let user = env("TERN_MARIA_USER")?;
    let port = env("TERN_MARIA_PORT")?;
    if !identifier(&user) || user.eq_ignore_ascii_case("root") {
        return Err(BAD);
    }
    let port = port
        .parse::<u16>()
        .ok()
        .filter(|p| *p >= 1024 && p.to_string() == port)
        .ok_or(BAD)?;
    let pinned_pw = private_file("TERN_MARIA_PASSWORD_FILE", 1025)?;
    #[cfg(unix)]
    let pw = &pinned_pw;
    #[cfg(windows)]
    let pw = &pinned_pw.file;
    let expected = pw.metadata().map_err(|_| BAD)?.len();
    let mut secret = zeroize::Zeroizing::new(Vec::with_capacity(1026));
    pw.take(1026).read_to_end(&mut secret).map_err(|_| BAD)?;
    if secret.len() as u64 != expected {
        return Err(BAD);
    }
    if secret.last() == Some(&b'\n') {
        secret.pop();
    }
    if secret.is_empty() || secret.len() > 1024 || secret.iter().any(|b| !(0x21..=0x7e).contains(b))
    {
        return Err(BAD);
    }
    secret.push(0);
    let mut ca = private_file("TERN_MARIA_CA_FILE", 65536)?;
    let mut leaf = private_file("TERN_MARIA_CERT_FILE", 65536)?;
    #[cfg(unix)]
    let (fingerprint, ca_path) = (
        verified_fingerprint(&mut ca, &mut leaf)?,
        CString::new(format!("/proc/self/fd/{}", ca.as_raw_fd())).unwrap(),
    );
    #[cfg(windows)]
    let (fingerprint, ca_path) = (
        verified_fingerprint(&mut ca.file, &mut leaf.file)?,
        CString::new(ca.path.to_str().filter(|s| s.is_ascii()).ok_or(BAD)?).map_err(|_| BAD)?,
    );
    let user = CString::new(user).unwrap();
    let db = CString::new(name).unwrap();
    let api = Api::load(engine)?;
    #[cfg(windows)]
    let plugin_dir = {
        let path = std::path::PathBuf::from(env("TERN_MARIA_DLL")?);
        let parent = path.parent().ok_or(BAD)?;
        if engine == Engine::MySql84 {
            // The library loader pins all DLLs in this directory. Independently
            // require the expected caching_sha2 plugin before any network IO.
            let plugin = parent.join("caching_sha2_password.dll");
            let _pin =
                tern_win_private::private_file(&plugin, 16 * 1024 * 1024).map_err(|_| BAD)?;
        }
        CString::new(parent.to_str().filter(|s| s.is_ascii()).ok_or(BAD)?).map_err(|_| BAD)?
    };
    let p = unsafe { (api.mysql_init)(ptr::null_mut()) };
    if p.is_null() {
        return Err(CONNECT);
    }
    let c = Conn {
        api,
        p,
        name: name.to_owned(),
        engine,
    };
    let result = (|| {
        // Values verified against MYSQL_OPT_* in the version-pinned C header.
        let timeout = 3u32;
        let tcp = 1u32;
        let zero = 0u8;
        let yes = 1u8;
        let no_local = 0u32;
        let packet = 1024 * 1024 as c_ulong;
        let opts = [
            (0, (&timeout as *const u32).cast()),
            (11, (&timeout as *const u32).cast()),
            (12, (&timeout as *const u32).cast()),
            (9, (&tcp as *const u32).cast()),
            (20, (&zero as *const u8).cast()),
            (21, (&yes as *const u8).cast()),
            (38, (&yes as *const u8).cast()),
            (27, ca_path.as_ptr().cast()),
            (8, (&no_local as *const u32).cast()),
            (39, (&packet as *const c_ulong).cast()),
            (41, c"TLSv1.2,TLSv1.3".as_ptr().cast()),
            (7006, fingerprint.as_ptr().cast()),
            (6000, ptr::null()),
        ];
        for (opt, value) in opts {
            if unsafe { (c.api.mysql_options)(p, opt, value) } != 0 {
                return Err(CONNECT);
            }
        }
        #[cfg(windows)]
        if unsafe { (c.api.mysql_options)(p, 22, plugin_dir.as_ptr().cast()) } != 0 {
            return Err(CONNECT);
        }
        if engine == Engine::MySql84 {
            // Explicitly require caching_sha2_password, never allow legacy
            // native-password/cleartext auth fallback on this target.
            for (option, value) in [
                (7026, c"caching_sha2_password".as_ptr().cast()),
                (23, c"caching_sha2_password".as_ptr().cast()),
                (36, (&zero as *const u8).cast()),
            ] {
                if unsafe { (c.api.mysql_options)(p, option, value) } != 0 {
                    return Err(CONNECT);
                }
            }
        }
        let end = Instant::now() + TIME;
        let mut out = ptr::null_mut();
        let status = unsafe {
            (c.api.mysql_real_connect_start)(
                &mut out,
                p,
                c"127.0.0.1".as_ptr(),
                user.as_ptr(),
                secret.as_ptr().cast(),
                db.as_ptr(),
                u32::from(port),
                ptr::null(),
                0,
            )
        };
        drive(&c, status, end, CONNECT, |ready| unsafe {
            (c.api.mysql_real_connect_cont)(&mut out, p, ready)
        })?;
        if out != p {
            return Err(CONNECT);
        }
        let cipher = unsafe { (c.api.mysql_get_ssl_cipher)(p) };
        if cipher.is_null() || unsafe { *cipher } == 0 {
            return Err(CONNECT);
        }
        let mut validation = c_uint::MAX;
        if unsafe { (c.api.mariadb_get_info)(p, 37, (&mut validation as *mut c_uint).cast()) } != 0
            || validation != 0
        {
            return Err(CONNECT);
        }
        // No SQL before independent CA/IP/leaf pin verification. Confirm the
        // selected engine against its authenticated server version, and use its
        // own bounded query setting (MySQL limits SELECT, other operations
        // retain our absolute client IO deadline and no retry semantics).
        let version = unsafe { (c.api.mysql_get_server_info)(p) };
        if version.is_null() {
            return Err(CONNECT);
        }
        let version = unsafe { CStr::from_ptr(version) }.to_bytes();
        let maria = version
            .windows(7)
            .any(|w| w.eq_ignore_ascii_case(b"mariadb"));
        let sql = match engine {
            Engine::MariaDb if maria => c"SET SESSION max_statement_time=2.5",
            Engine::MySql84 if !maria && version.starts_with(b"8.4.") => {
                c"SET SESSION max_execution_time=2500"
            }
            _ => return Err(CONNECT),
        };
        let mut cmd = -1;
        let status = unsafe {
            (c.api.mysql_real_query_start)(
                &mut cmd,
                p,
                sql.as_ptr(),
                sql.to_bytes().len() as c_ulong,
            )
        };
        drive(&c, status, end, CONNECT, |ready| unsafe {
            (c.api.mysql_real_query_cont)(&mut cmd, p, ready)
        })?;
        if cmd != 0
            || unsafe { (c.api.mysql_field_count)(p) } != 0
            || unsafe { (c.api.mysql_more_results)(p) } != 0
        {
            return Err(CONNECT);
        }
        Ok(())
    })();
    drop(secret);
    // On asynchronous failure, abandoning the handle is safe because caller
    // immediately exits the process. Never block trying to drain the socket.
    if let Err(e) = result {
        std::mem::forget(c);
        return Err(e);
    }
    Ok(c)
}
// MYSQL_BIND size 112, alignment 8, offsets pinned by the Connector/C
// 3.4.10 x86-64 C ABI probe. All unused fields are initially zero, as
// required by the official C prepared-statement API. Connector/C owns
// internal function fields and copies our bindings before use. All storage
// referenced by the bind remains alive through execution/fetch and close.
// Windows LLP64 differs from Linux LP64: unsigned long is 32-bit.
// These values must pass an independent Connector/C 3.4.10 C header
// probe on the native Windows runner before this target is exposed.
#[cfg(unix)]
const BIND_SIZE: usize = 112;
#[cfg(windows)]
const BIND_SIZE: usize = 104;
#[cfg(unix)]
const BIND_TYPE: usize = 96;
#[cfg(windows)]
const BIND_TYPE: usize = 84;
#[cfg(unix)]
const BIND_UNSIGNED: usize = 101;
#[cfg(windows)]
const BIND_UNSIGNED: usize = 89;
#[cfg(unix)]
const FIELD_TYPE: usize = 112;
#[cfg(windows)]
const FIELD_TYPE: usize = 104;
#[cfg(unix)]
const FIELD_FLAGS: usize = 100;
#[cfg(windows)]
const FIELD_FLAGS: usize = 92;
#[repr(C, align(8))]
struct Bind([u8; BIND_SIZE]);
impl Bind {
    fn integer(
        buffer: *mut u64,
        length: *mut c_ulong,
        is_null: *mut c_char,
        error: *mut c_char,
        unsigned: bool,
    ) -> Self {
        let mut b = Self([0; BIND_SIZE]);
        macro_rules! put {
            ($offset:expr,$ty:ty,$value:expr) => {
                // SAFETY: checked ABI offsets, correctly sized storage.
                unsafe { ptr::write_unaligned(b.0.as_mut_ptr().add($offset).cast::<$ty>(), $value) }
            };
        }
        put!(0, *mut c_ulong, length);
        put!(8, *mut c_char, is_null);
        put!(16, *mut u64, buffer);
        put!(24, *mut c_char, error);
        put!(64, c_ulong, 8);
        put!(BIND_TYPE, c_int, 8); // MYSQL_TYPE_LONGLONG
        b.0[BIND_UNSIGNED] = u8::from(unsigned);
        b
    }
}
// A scalar operation cannot use the result-bearing INSERT/DELETE/REPLACE
// ... RETURNING syntax to bypass the separate write grant. Limit the
// current query surface to ordinary SELECT literals, with no leading SQL
// comments/CTEs. This is not a SQL sandbox: SELECT can invoke server
// functions or side effects if the operator grants those privileges.
fn scalar_select(sql: &[u8]) -> bool {
    let start = sql
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(sql.len());
    let rest = &sql[start..];
    rest.get(..6)
        .is_some_and(|s| s.eq_ignore_ascii_case(b"SELECT"))
        && rest.get(6).is_some_and(|b| b.is_ascii_whitespace())
}
fn prepared(c: &Conn, sql: &CStr, param: Option<i64>, command: bool) -> R<i64> {
    let length = sql.to_bytes().len();
    if !(1..=8192).contains(&length) || (!command && !scalar_select(sql.to_bytes())) {
        return Err(QUERY);
    }
    // Separate explicit runtime write grant, checked before sending SQL.
    if command && env("TERN_ALLOW_MARIA_WRITE")? != c.name {
        return Err(BAD);
    }
    let end = Instant::now()
        + match c.engine {
            Engine::MariaDb => TIME,
            Engine::MySql84 => MYSQL_PREPARED_TIME,
        };
    let stmt = unsafe { (c.api.mysql_stmt_init)(c.p) };
    if stmt.is_null() {
        return Err(QUERY);
    }
    // Every error is fail-stop at the public entry point. An incomplete
    // server response is never drained synchronously or retried.
    let mut result = -1;
    let status = unsafe {
        (c.api.mysql_stmt_prepare_start)(&mut result, stmt, sql.as_ptr(), length as c_ulong)
    };
    drive(c, status, end, QUERY, |ready| unsafe {
        (c.api.mysql_stmt_prepare_cont)(&mut result, stmt, ready)
    })?;
    // Check parameter count and the command/query shape BEFORE executing.
    // This prevents, e.g., DELETE through a scalar API with a writer role.
    if result != 0
        || unsafe { (c.api.mysql_stmt_param_count)(stmt) } != c_ulong::from(param.is_some())
        || unsafe { (c.api.mysql_stmt_field_count)(stmt) } != u32::from(!command)
    {
        return Err(QUERY);
    }
    // One optional signed Int; native binary parameter, never interpolated.
    let mut input = param.unwrap_or_default() as u64;
    let mut input_len = 8;
    let mut input_null = 0;
    let mut input_error = 0;
    let mut binding = Bind::integer(
        &mut input,
        &mut input_len,
        &mut input_null,
        &mut input_error,
        false,
    );
    if param.is_some() && unsafe { (c.api.mysql_stmt_bind_param)(stmt, &mut binding) } != 0 {
        return Err(QUERY);
    }
    result = -1;
    let status = unsafe { (c.api.mysql_stmt_execute_start)(&mut result, stmt) };
    drive(c, status, end, QUERY, |ready| unsafe {
        (c.api.mysql_stmt_execute_cont)(&mut result, stmt, ready)
    })?;
    if result != 0
        || unsafe { (c.api.mysql_stmt_field_count)(stmt) } != u32::from(!command)
        || unsafe { (c.api.mysql_stmt_more_results)(stmt) } != 0
        || unsafe { (c.api.mysql_more_results)(c.p) } != 0
    {
        return Err(QUERY);
    }
    let mut output = 0u64;
    let mut output_len = 0;
    let mut output_null = 0;
    let mut output_error = 0;
    let value = if command {
        i64::try_from(unsafe { (c.api.mysql_stmt_affected_rows)(stmt) }).map_err(|_| QUERY)?
    } else {
        let res = unsafe { (c.api.mysql_stmt_result_metadata)(stmt) };
        if res.is_null() || unsafe { (c.api.mysql_num_fields)(res) } != 1 {
            return Err(QUERY);
        }
        let field = unsafe { (c.api.mysql_fetch_field_direct)(res, 0) };
        if field.is_null() {
            return Err(QUERY);
        }
        // MYSQL_FIELD type and flags offsets (128-byte C struct).
        let ty = unsafe { ptr::read_unaligned(field.cast::<u8>().add(FIELD_TYPE).cast::<c_int>()) };
        let flags =
            unsafe { ptr::read_unaligned(field.cast::<u8>().add(FIELD_FLAGS).cast::<c_uint>()) };
        unsafe { (c.api.mysql_free_result)(res) };
        if !matches!(ty, 1 | 2 | 3 | 8 | 9) {
            return Err(QUERY);
        }
        let unsigned = flags & 32 != 0; // UNSIGNED_FLAG
        let mut out_bind = Bind::integer(
            &mut output,
            &mut output_len,
            &mut output_null,
            &mut output_error,
            unsigned,
        );
        if unsafe { (c.api.mysql_stmt_bind_result)(stmt, &mut out_bind) } != 0 {
            return Err(QUERY);
        }
        let fetch = || -> R<c_int> {
            let mut ret = -1;
            let status = unsafe { (c.api.mysql_stmt_fetch_start)(&mut ret, stmt) };
            drive(c, status, end, QUERY, |ready| unsafe {
                (c.api.mysql_stmt_fetch_cont)(&mut ret, stmt, ready)
            })?;
            Ok(ret)
        };
        if fetch()? != 0 || output_null != 0 || output_error != 0 || output_len != 8 {
            return Err(QUERY);
        }
        let number = if unsigned {
            i64::try_from(output).map_err(|_| QUERY)?
        } else {
            output as i64
        };
        // Exactly one row. 100 is MYSQL_NO_DATA; truncation/error rejected.
        if fetch()? != 100 || unsafe { (c.api.mysql_stmt_more_results)(stmt) } != 0 {
            return Err(QUERY);
        }
        number
    };
    let mut close = -1;
    let status = unsafe { (c.api.mysql_stmt_close_start)(&mut close, stmt) };
    drive(c, status, end, QUERY, |ready| unsafe {
        (c.api.mysql_stmt_close_cont)(&mut close, stmt, ready)
    })?;
    if close != 0 || unsafe { (c.api.mysql_more_results)(c.p) } != 0 {
        return Err(QUERY);
    }
    Ok(value)
}
/// # Safety
/// Pointer is valid compiler-provided static logical name.
#[no_mangle]
pub unsafe extern "C" fn tern_db_maria_open(profile: S) -> i64 {
    if profile.is_null() {
        stop(BAD)
    }
    let name = unsafe { CStr::from_ptr(profile) }
        .to_str()
        .unwrap_or_else(|_| stop(BAD));
    CONN.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_some() {
            stop("MariaDB connection already open")
        }
        *slot = Some(connect(name).unwrap_or_else(|e| stop(e)));
    });
    0
}
fn dispatch(sql: S, param: Option<i64>, command: bool) -> i64 {
    if sql.is_null() {
        stop(QUERY)
    }
    // Safe at the compiler-generated ABI; public wrappers document contract.
    let sql = unsafe { CStr::from_ptr(sql) };
    CONN.with(|slot| {
        slot.borrow()
            .as_ref()
            .ok_or("call db.maria_open first")
            .and_then(|c| prepared(c, sql, param, command))
    })
    .unwrap_or_else(|e| stop(e))
}
/// # Safety
/// Pointer is valid compiler-provided static SQL literal.
#[no_mangle]
pub unsafe extern "C" fn tern_db_maria_query(sql: S) -> i64 {
    dispatch(sql, None, false)
}
/// # Safety
/// Pointer is valid compiler-provided static SQL literal.
#[no_mangle]
pub unsafe extern "C" fn tern_db_maria_query_int(sql: S, value: i64) -> i64 {
    dispatch(sql, Some(value), false)
}
/// # Safety
/// Pointer is valid compiler-provided static SQL literal.
#[no_mangle]
pub unsafe extern "C" fn tern_db_maria_exec(sql: S) -> i64 {
    dispatch(sql, None, true)
}
/// # Safety
/// Pointer is valid compiler-provided static SQL literal.
#[no_mangle]
pub unsafe extern "C" fn tern_db_maria_bind_int(sql: S, value: i64) -> i64 {
    dispatch(sql, Some(value), true)
}
