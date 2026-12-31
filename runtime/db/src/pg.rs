//! PostgreSQL scalar queries through lazily loaded system libpq. Operator grants,
//! loopback TLS, extended single-statement protocol, and absolute I/O deadlines.
#[cfg(unix)]
use libc::{POLLIN, POLLOUT};
use std::{
    cell::RefCell,
    ffi::{c_char, c_int, c_void, CStr, CString},
    io::{Read, Seek, SeekFrom},
    path::Path,
    ptr,
    time::{Duration, Instant},
};
#[cfg(unix)]
use std::{
    fs::{self, File},
    os::fd::{AsRawFd, FromRawFd},
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::Component,
};
#[cfg(windows)]
use windows_sys::Win32::Networking::WinSock as ws;
#[cfg(windows)]
use ws::{POLLIN, POLLOUT};
type P = *mut c_void;
type S = *const c_char;
type R<T> = Result<T, &'static str>;
const BAD: &str = "PostgreSQL configuration or permission denied";
const CONNECT: &str = "PostgreSQL connection failed (check service, TLS and credentials)";
const COMMAND: &str =
    "PostgreSQL command failed or returned unexpected result (write may be ambiguous)";
const WRITE_GRANT: &str = "PostgreSQL command requires matching TERN_ALLOW_PG_WRITE";
const QUERY: &str = "PostgreSQL query failed or did not return exactly one integer";
const TIME: Duration = Duration::from_secs(3);
fn stop(message: &str) -> ! {
    eprintln!("TERN-R0302: {message}");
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
struct Library(tern_win_private::PrivateLibrary);
impl Library {
    fn load() -> R<Self> {
        #[cfg(unix)]
        {
            let p =
                unsafe { libc::dlopen(c"libpq.so.5".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
            if p.is_null() {
                Err("system libpq.so.5 unavailable")
            } else {
                Ok(Self(p))
            }
        }
        #[cfg(windows)]
        {
            let p = env("TERN_PG_DLL")?;
            tern_win_private::PrivateLibrary::open(Path::new(&p), "libpq.dll")
                .map(Self)
                .map_err(|_| "private PostgreSQL libpq.dll unavailable")
        }
    }
    unsafe fn symbol(&self, name: &CStr) -> P {
        #[cfg(unix)]
        {
            unsafe { libc::dlsym(self.0, name.as_ptr()) }
        }
        #[cfg(windows)]
        {
            unsafe { self.0.symbol(name) }
        }
    }
}
macro_rules! api {
    ($($name:ident:$t:ty),* $(,)?) => {
        #[allow(non_snake_case)]
        struct Api { $($name:$t,)* _library:Library }
        impl Api {
            #[allow(non_snake_case)]
            fn load()->R<Self> {
                // SAFETY: operator's system libpq ABI v5; each required symbol checked.
                unsafe {
                    let lib=Library::load()?;
                    $(let symbol=CStr::from_bytes_with_nul(concat!(stringify!($name),"\0").as_bytes()).map_err(|_| BAD)?;
                    let $name=lib.symbol(symbol);
                    if $name.is_null(){return Err("incompatible system libpq")}
                    let $name=std::mem::transmute::<P,$t>($name);)*
                    #[cfg(windows)]
                    {
                        let symbol=lib.symbol(c"PQlibVersion");
                        if symbol.is_null(){return Err("incompatible PostgreSQL libpq")}
                        let version=std::mem::transmute::<P,unsafe extern "C" fn()->c_int>(symbol)();
                        if !(170000..180000).contains(&version) {return Err("Windows PostgreSQL requires libpq 17.x")}
                    }
                    Ok(Self{$($name,)* _library:lib})
                }
            }
        }
    }
}
type Notice = unsafe extern "C" fn(P, S);
api! {
    PQconnectStartParams: unsafe extern "C" fn(*const S,*const S,c_int)->P,
    PQconnectPoll: unsafe extern "C" fn(P)->c_int,
    PQstatus: unsafe extern "C" fn(P)->c_int,
    PQfinish: unsafe extern "C" fn(P),
    PQsocket: unsafe extern "C" fn(P)->c_int,
    PQsslInUse: unsafe extern "C" fn(P)->c_int,
    PQsetnonblocking: unsafe extern "C" fn(P,c_int)->c_int,
    PQsetNoticeProcessor: unsafe extern "C" fn(P,Option<Notice>,P)->Option<Notice>,
    PQsendQueryParams: unsafe extern "C" fn(P,S,c_int,*const u32,*const S,*const c_int,*const c_int,c_int)->c_int,
    PQsetSingleRowMode: unsafe extern "C" fn(P)->c_int,
    PQflush: unsafe extern "C" fn(P)->c_int,
    PQconsumeInput: unsafe extern "C" fn(P)->c_int,
    PQisBusy: unsafe extern "C" fn(P)->c_int,
    PQgetResult: unsafe extern "C" fn(P)->P,
    PQresultStatus: unsafe extern "C" fn(P)->c_int,
    PQclear: unsafe extern "C" fn(P),
    PQntuples: unsafe extern "C" fn(P)->c_int,
    PQnfields: unsafe extern "C" fn(P)->c_int,
    PQftype: unsafe extern "C" fn(P,c_int)->u32,
    PQgetisnull: unsafe extern "C" fn(P,c_int,c_int)->c_int,
    PQgetlength: unsafe extern "C" fn(P,c_int,c_int)->c_int,
    PQgetvalue: unsafe extern "C" fn(P,c_int,c_int)->S,
    PQcmdTuples: unsafe extern "C" fn(P)->S,
}
struct Conn {
    api: Api,
    ptr: P,
    profile: String,
}
impl Drop for Conn {
    fn drop(&mut self) {
        unsafe { (self.api.PQfinish)(self.ptr) }
    }
}
struct ResultGuard<'a> {
    api: &'a Api,
    ptr: P,
}
impl Drop for ResultGuard<'_> {
    fn drop(&mut self) {
        unsafe { (self.api.PQclear)(self.ptr) }
    }
}
unsafe extern "C" fn quiet(_: P, _: S) {}
thread_local! { static CONN:RefCell<Option<Conn>>=const{RefCell::new(None)}; }
fn identifier(s: &str) -> bool {
    s.len() <= 63
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
fn env(key: &str) -> R<String> {
    std::env::var(key).map_err(|_| BAD)
}
#[cfg(unix)]
fn open_at(dir: c_int, n: &[u8], flags: c_int) -> R<File> {
    let n = CString::new(n).map_err(|_| BAD)?;
    let fd = unsafe { libc::openat(dir, n.as_ptr(), flags | libc::O_CLOEXEC | libc::O_NOFOLLOW) };
    if fd < 0 {
        Err(BAD)
    } else {
        Ok(unsafe { File::from_raw_fd(fd) })
    }
}
#[cfg(unix)]
fn private_file(key: &str, max: u64) -> R<File> {
    let name = env(key)?;
    let path = Path::new(&name);
    if name.len() > 4096 || !path.is_absolute() || fs::canonicalize(path).map_err(|_| BAD)? != path
    {
        return Err(BAD);
    }
    let parent = path.parent().filter(|p| *p != Path::new("/")).ok_or(BAD)?;
    let flags = libc::O_RDONLY | libc::O_DIRECTORY;
    let mut dir = open_at(libc::AT_FDCWD, b"/", flags)?;
    for c in parent.components() {
        match c {
            Component::RootDir => {}
            Component::Normal(n) => dir = open_at(dir.as_raw_fd(), n.as_bytes(), flags)?,
            _ => return Err(BAD),
        }
    }
    let uid = unsafe { libc::geteuid() };
    let m = dir.metadata().map_err(|_| BAD)?;
    if !m.is_dir() || m.uid() != uid || m.mode() & 0o7777 != 0o700 {
        return Err(BAD);
    }
    let f = open_at(
        dir.as_raw_fd(),
        path.file_name().ok_or(BAD)?.as_bytes(),
        libc::O_RDONLY | libc::O_NONBLOCK,
    )?;
    let m = f.metadata().map_err(|_| BAD)?;
    if !m.is_file()
        || m.uid() != uid
        || m.nlink() != 1
        || m.mode() & 0o7777 != 0o600
        || m.len() == 0
        || m.len() > max
    {
        return Err(BAD);
    }
    Ok(f)
}
#[cfg(unix)]
fn wait_socket(c: &Conn, events: i16, end: Instant, error: &'static str) -> R<()> {
    loop {
        let ms = end
            .checked_duration_since(Instant::now())
            .ok_or(error)?
            .as_millis()
            .clamp(1, 3000) as c_int;
        let fd = unsafe { (c.api.PQsocket)(c.ptr) };
        if fd < 0 {
            return Err(error);
        }
        let mut p = libc::pollfd {
            fd,
            events,
            revents: 0,
        };
        let n = unsafe { libc::poll(&mut p, 1, ms) };
        if n < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
            continue;
        }
        if n <= 0
            || p.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0
            || p.revents & events == 0
        {
            return Err(error);
        }
        if Instant::now() >= end {
            return Err(error);
        }
        return Ok(());
    }
}
#[cfg(windows)]
fn private_file(key: &str, max: u64) -> R<tern_win_private::PinnedPrivate> {
    tern_win_private::private_file(Path::new(&env(key)?), max).map_err(|_| BAD)
}
#[cfg(windows)]
fn wait_socket(c: &Conn, events: i16, end: Instant, error: &'static str) -> R<()> {
    loop {
        let ms = end
            .checked_duration_since(Instant::now())
            .ok_or(error)?
            .as_millis()
            .clamp(1, 3000) as c_int;
        let fd = unsafe { (c.api.PQsocket)(c.ptr) };
        if fd < 0 {
            return Err(error);
        }
        let mut p = ws::WSAPOLLFD {
            fd: fd as usize,
            events,
            revents: 0,
        };
        let n = unsafe { ws::WSAPoll(&mut p, 1, ms) };
        if n < 0 && unsafe { ws::WSAGetLastError() } == ws::WSAEINTR {
            continue;
        }
        if n <= 0
            || p.revents & (ws::POLLERR | ws::POLLHUP | ws::POLLNVAL) != 0
            || p.revents & events == 0
            || Instant::now() >= end
        {
            return Err(error);
        }
        return Ok(());
    }
}
fn connect(name: &str) -> R<Conn> {
    if !identifier(name)
        || env("TERN_ALLOW_PG")? != name
        || std::env::vars_os().any(|(k, _)| {
            #[cfg(unix)]
            {
                k.as_bytes().starts_with(b"PG")
            }
            #[cfg(windows)]
            {
                k.as_encoded_bytes()
                    .get(..2)
                    .is_some_and(|p| p.eq_ignore_ascii_case(b"PG"))
            }
        })
    {
        return Err(BAD);
    }
    let user = env("TERN_PG_USER")?;
    let port = env("TERN_PG_PORT")?;
    if !identifier(&user)
        || port
            .parse::<u16>()
            .ok()
            .filter(|p| *p >= 1024)
            .map(|p| p.to_string())
            .as_deref()
            != Some(port.as_str())
    {
        return Err(BAD);
    }
    let pinned_password = private_file("TERN_PG_PASSWORD_FILE", 1025)?;
    #[cfg(unix)]
    let password = &pinned_password;
    #[cfg(windows)]
    let password = &pinned_password.file;
    let expected = password.metadata().map_err(|_| BAD)?.len();
    let mut secret = zeroize::Zeroizing::new(Vec::with_capacity(1026));
    password
        .take(1026)
        .read_to_end(&mut secret)
        .map_err(|_| BAD)?;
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
    // Pin the checked certificate inode through /proc/self/fd, not a mutable path.
    let mut ca = private_file("TERN_PG_CA_FILE", 65536)?;
    #[cfg(unix)]
    let (ca_path, null_pass, absent) = {
        ca.seek(SeekFrom::Start(0)).map_err(|_| BAD)?;
        (
            format!("/proc/self/fd/{}", ca.as_raw_fd()),
            "/dev/null".to_owned(),
            "/proc/self/fd/-1".to_owned(),
        )
    };
    #[cfg(windows)]
    let (ca_path, null_pass, absent) = {
        ca.file.seek(SeekFrom::Start(0)).map_err(|_| BAD)?;
        // C library receives an exact ASCII path; the credential and all
        // ancestors remain pinned, sharing read only, throughout handshake.
        let path = ca
            .path
            .to_str()
            .filter(|s| s.is_ascii())
            .ok_or(BAD)?
            .to_owned();
        let missing = ca
            .path
            .parent()
            .ok_or(BAD)?
            .join("tern-db-disabled-client-credentials-do-not-create");
        match missing.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Err(BAD),
        }
        let missing = missing
            .to_str()
            .filter(|s| s.is_ascii())
            .ok_or(BAD)?
            .to_owned();
        (path, missing.clone(), missing)
    };
    let pairs = [
        ("host", "localhost"),
        ("hostaddr", "127.0.0.1"),
        ("port", port.as_str()),
        ("dbname", name),
        ("user", &user),
        ("sslmode", "verify-full"),
        ("sslrootcert", &ca_path),
        ("gssencmode", "disable"),
        ("passfile", null_pass.as_str()),
        ("sslcert", absent.as_str()),
        ("sslkey", absent.as_str()),
        ("sslcrl", absent.as_str()),
        ("sslcrldir", absent.as_str()),
        #[cfg(windows)]
        ("require_auth", "scram-sha-256"),
        #[cfg(windows)]
        ("sslcertmode", "disable"),
        (
            "options",
            "-c statement_timeout=2500 -c lock_timeout=1000 -c search_path=pg_catalog,public",
        ),
        ("application_name", "TernDB"),
    ];
    let mut keys: Vec<CString> = pairs
        .iter()
        .map(|(k, _)| CString::new(*k).unwrap())
        .collect();
    keys.push(CString::new("password").unwrap());
    let values: Vec<CString> = pairs
        .iter()
        .map(|(_, v)| CString::new(*v).unwrap())
        .collect();
    let mut kp: Vec<S> = keys.iter().map(|s| s.as_ptr()).collect();
    kp.push(ptr::null());
    let mut vp: Vec<S> = values.iter().map(|s| s.as_ptr()).collect();
    vp.push(secret.as_ptr().cast());
    vp.push(ptr::null());
    let api = Api::load()?;
    let end = Instant::now() + TIME;
    let p = unsafe { (api.PQconnectStartParams)(kp.as_ptr(), vp.as_ptr(), 0) };
    drop(secret);
    if p.is_null() {
        return Err(CONNECT);
    }
    let c = Conn {
        api,
        ptr: p,
        profile: name.to_owned(),
    };
    unsafe { (c.api.PQsetNoticeProcessor)(p, Some(quiet), ptr::null_mut()) };
    loop {
        if Instant::now() >= end {
            return Err(CONNECT);
        }
        match unsafe { (c.api.PQconnectPoll)(p) } {
            1 => wait_socket(&c, POLLIN, end, CONNECT)?,
            2 => wait_socket(&c, POLLOUT, end, CONNECT)?,
            3 => break,
            _ => return Err(CONNECT),
        }
    }
    unsafe {
        if (c.api.PQstatus)(p) != 0
            || (c.api.PQsslInUse)(p) != 1
            || (c.api.PQsetnonblocking)(p, 1) != 0
        {
            return Err(CONNECT);
        }
    }
    Ok(c)
}
// Command result must be one exact PGRES_COMMAND_OK, never a tuple,
// COPY stream or multiple result. Closing on ambiguous failure avoids retry.
fn affected_count(s: &[u8]) -> R<i64> {
    if s.is_empty() {
        return Ok(0);
    }
    if s.len() > 19 || !s.iter().all(u8::is_ascii_digit) {
        return Err(COMMAND);
    }
    let text = std::str::from_utf8(s).map_err(|_| COMMAND)?;
    let n = text.parse::<i64>().map_err(|_| COMMAND)?;
    if n.to_string() != text {
        return Err(COMMAND);
    }
    Ok(n)
}
#[derive(Clone, Copy)]
enum Mode {
    Int,
    Text,
    Command,
}
enum Value {
    Int(i64),
    Text(String),
}
fn query(c: &Conn, sql: &CStr, values: &[CString], mode: Mode) -> R<Value> {
    let command = matches!(mode, Mode::Command);
    if command && env("TERN_ALLOW_PG_WRITE").as_deref() != Ok(c.profile.as_str()) {
        return Err(WRITE_GRANT);
    }
    let error = if command { COMMAND } else { QUERY };
    if sql.to_bytes().is_empty() || sql.to_bytes().len() > 8192 {
        return Err(error);
    }
    if values.len() > 2 {
        return Err(error);
    }
    let mut params = [ptr::null(); 2];
    for (i, value) in values.iter().enumerate() {
        params[i] = value.as_ptr();
    }
    let a = &c.api;
    let p = c.ptr;
    let end = Instant::now() + TIME;
    // SAFETY: live connection on this thread; parameter strings valid for send call.
    unsafe {
        if (a.PQsendQueryParams)(
            p,
            sql.as_ptr(),
            values.len() as c_int,
            ptr::null(),
            params.as_ptr(),
            ptr::null(),
            ptr::null(),
            0,
        ) != 1
            || (a.PQsetSingleRowMode)(p) != 1
        {
            return Err(error);
        }
        loop {
            match (a.PQflush)(p) {
                0 => break,
                1 => wait_socket(c, POLLOUT, end, error)?,
                _ => return Err(error),
            }
        }
        let mut result = None;
        let mut finished = false;
        loop {
            if Instant::now() >= end || (a.PQconsumeInput)(p) != 1 {
                return Err(error);
            }
            if (a.PQisBusy)(p) != 0 {
                wait_socket(c, POLLIN, end, error)?;
                continue;
            }
            let raw = (a.PQgetResult)(p);
            if raw.is_null() {
                return if finished {
                    result.ok_or(error)
                } else {
                    Err(error)
                };
            }
            let guard = ResultGuard { api: a, ptr: raw };
            match (a.PQresultStatus)(guard.ptr) {
                1 if command
                    && result.is_none()
                    && !finished
                    && (a.PQntuples)(raw) == 0
                    && (a.PQnfields)(raw) == 0 =>
                {
                    let count = (a.PQcmdTuples)(raw);
                    if count.is_null() {
                        return Err(COMMAND);
                    }
                    result = Some(Value::Int(affected_count(
                        CStr::from_ptr(count).to_bytes(),
                    )?));
                    finished = true;
                }
                9 if !command
                    && result.is_none()
                    && !finished
                    && (a.PQntuples)(raw) == 1
                    && (a.PQnfields)(raw) == 1
                    && (a.PQgetisnull)(raw, 0, 0) == 0 =>
                {
                    let oid = (a.PQftype)(raw, 0);
                    let len = (a.PQgetlength)(raw, 0, 0);
                    let s = (a.PQgetvalue)(raw, 0, 0);
                    if s.is_null() {
                        return Err(error);
                    }
                    match mode {
                        Mode::Int if matches!(oid, 20 | 21 | 23) && (1..=20).contains(&len) => {
                            let text = std::str::from_utf8(std::slice::from_raw_parts(
                                s.cast(),
                                len as usize,
                            ))
                            .map_err(|_| error)?;
                            let n = text.parse::<i64>().map_err(|_| error)?;
                            if n.to_string() != text {
                                return Err(error);
                            }
                            result = Some(Value::Int(n));
                        }
                        Mode::Text
                            if matches!(oid, 25 | 1043)
                                && (0..=super::MAX_TEXT_VALUE as c_int).contains(&len) =>
                        {
                            let bytes = std::slice::from_raw_parts(s.cast(), len as usize);
                            if bytes.contains(&0) {
                                return Err(error);
                            }
                            let text = std::str::from_utf8(bytes).map_err(|_| error)?;
                            result = Some(Value::Text(text.to_owned()));
                        }
                        _ => return Err(error),
                    }
                }
                2 if !command
                    && result.is_some()
                    && !finished
                    && (a.PQntuples)(raw) == 0
                    && (a.PQnfields)(raw) == 1 =>
                {
                    finished = true
                }
                _ => return Err(error),
            }
        }
    }
}
fn query_entry_value(sql: &CStr, values: &[CString], mode: Mode) -> Value {
    let out = CONN.with(|slot| {
        let mut slot = slot.borrow_mut();
        let result = slot
            .as_ref()
            .ok_or("call db.pg_open first")
            .and_then(|c| query(c, sql, values, mode));
        if result.is_err() {
            slot.take();
        }
        result
    });
    out.unwrap_or_else(|e| stop(e))
}
fn int_arg(value: i64) -> CString {
    CString::new(value.to_string()).expect("Int has no NUL")
}
fn text_arg(value: &str) -> CString {
    if value.len() > super::MAX_TEXT_VALUE {
        stop("PostgreSQL Text parameter exceeds budget");
    }
    CString::new(value).unwrap_or_else(|_| stop("PostgreSQL Text parameter contains NUL"))
}
fn scalar(v: Value) -> i64 {
    match v {
        Value::Int(n) => n,
        Value::Text(_) => unreachable!("integer mode"),
    }
}
fn text_result(v: Value) -> String {
    match v {
        Value::Text(s) => s,
        Value::Int(_) => unreachable!("text mode"),
    }
}
fn query_entry(sql: &CStr, value: Option<i64>, command: bool) -> i64 {
    let params = value.map(int_arg).into_iter().collect::<Vec<_>>();
    scalar(query_entry_value(
        sql,
        &params,
        if command { Mode::Command } else { Mode::Int },
    ))
}
pub(crate) fn bind_text(sql: &CStr, value: &str) -> i64 {
    scalar(query_entry_value(sql, &[text_arg(value)], Mode::Command))
}
pub(crate) fn bind_int_text(sql: &CStr, id: i64, value: &str) -> i64 {
    scalar(query_entry_value(
        sql,
        &[int_arg(id), text_arg(value)],
        Mode::Command,
    ))
}
pub(crate) fn query_text(sql: &CStr) -> String {
    text_result(query_entry_value(sql, &[], Mode::Text))
}
pub(crate) fn query_text_int(sql: &CStr, id: i64) -> String {
    text_result(query_entry_value(sql, &[int_arg(id)], Mode::Text))
}
pub(crate) fn query_text_owned(sql: &CStr, value: &str) -> String {
    text_result(query_entry_value(sql, &[text_arg(value)], Mode::Text))
}
/// # Safety
/// Pointer is a valid compiler-provided static UTF-8 name.
#[no_mangle]
pub unsafe extern "C" fn tern_db_pg_open(name: S) -> i64 {
    let name = unsafe { super::static_text(name) };
    CONN.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_some() {
            stop("PostgreSQL connection already open")
        }
        *slot = Some(connect(name).unwrap_or_else(|e| stop(e)));
    });
    0
}
/// # Safety
/// Pointer is a valid compiler-provided static SQL string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_pg_query(sql: S) -> i64 {
    query_entry(unsafe { CStr::from_ptr(sql) }, None, false)
}
/// # Safety
/// Pointer is a valid compiler-provided static SQL string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_pg_query_int(sql: S, v: i64) -> i64 {
    query_entry(unsafe { CStr::from_ptr(sql) }, Some(v), false)
}

/// # Safety
/// Pointer is valid compiler-provided static command SQL.
#[no_mangle]
pub unsafe extern "C" fn tern_db_pg_exec(sql: S) -> i64 {
    query_entry(unsafe { CStr::from_ptr(sql) }, None, true)
}
/// # Safety
/// Pointer is valid compiler-provided static command SQL.
#[no_mangle]
pub unsafe extern "C" fn tern_db_pg_bind_int(sql: S, v: i64) -> i64 {
    query_entry(unsafe { CStr::from_ptr(sql) }, Some(v), true)
}
#[cfg(test)]
mod command_tests {
    use super::*;
    #[test]
    fn count() {
        for (s, n) in [
            (b"".as_slice(), 0),
            (b"0", 0),
            (b"1", 1),
            (b"9223372036854775807", i64::MAX),
        ] {
            assert_eq!(affected_count(s), Ok(n))
        }
        for s in [
            b"-1".as_slice(),
            b"+1",
            b"01",
            b"9223372036854775808",
            b" 1",
            b"1 ",
            b"1.0",
            b"abc",
            b"99999999999999999999",
        ] {
            assert!(affected_count(s).is_err())
        }
    }
}
