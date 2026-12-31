//! Restricted MongoDB 1.30.4 C-driver ABI, Linux x86-64; optional lazy
//! library, TLS/SCRAM, exact BSON Int64 records, fail-stop operation budget.
#[cfg(unix)]
mod private;
#[cfg(windows)]
#[path = "private_windows.rs"]
mod private;
use private::{env, identifier, private_file};
use std::{
    cell::RefCell,
    ffi::{c_char, c_int, c_void, CStr, CString},
    io::Read,
    ptr,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
#[cfg(unix)]
use std::{
    fs::File,
    os::{fd::AsRawFd, unix::ffi::OsStrExt},
};
#[cfg(windows)]
type PrivateCa = tern_win_private::PinnedPrivate;
#[cfg(unix)]
type PrivateCa = File;
type P = *mut c_void;
type S = *const c_char;
type R<T> = Result<T, &'static str>;
const BAD: &str = "MongoDB configuration or permission denied";
const CONNECT: &str = "MongoDB connection failed (check service, TLS and credentials)";
const QUERY: &str = "MongoDB document operation failed or invalid record";
const ABI: &str = "MongoDB C driver and BSON 1.30.4 x86-64 required";
const TIME: Duration = Duration::from_secs(3);

fn stop(message: &str) -> ! {
    eprintln!("TERN-R0305: {message}");
    std::process::exit(72)
}
// Per-phase Driver timeouts are not a total deadline. A watchdog exits
// the standalone process even if a native C call becomes unresponsive.
// No retries and no blocking drain on timeout. A committed write can
// still be ambiguous if its response was lost; it is not automatically retried.
fn bounded<T>(f: impl FnOnce() -> R<T>) -> R<T> {
    let deadline = Instant::now() + TIME;
    let (done, wait) = mpsc::sync_channel(1);
    let watchdog = thread::Builder::new()
        .name("tern-mongodb-deadline".into())
        .spawn(move || {
            if wait
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .is_err()
            {
                // Avoid allocator/stdio locks held by a hung native library.
                // Hard timeout is signalled by exit 72; no blocking logging.
                #[cfg(unix)]
                unsafe {
                    libc::_exit(72)
                }
                #[cfg(windows)]
                {
                    use windows_sys::Win32::System::Threading::{
                        GetCurrentProcess, TerminateProcess,
                    };
                    unsafe {
                        TerminateProcess(GetCurrentProcess(), 72);
                    }
                    // No blocking stdio/allocator on the watchdog path.
                    std::process::abort()
                }
            }
        })
        .map_err(|_| QUERY)?;
    let result = f();
    if Instant::now() >= deadline {
        // Watchdog also terminates if it wins the race.
        stop("MongoDB operation deadline exceeded");
    }
    done.send(()).map_err(|_| QUERY)?;
    watchdog.join().map_err(|_| QUERY)?;
    result
}

// ABI verified using independent C header probe. bson_iter_t has size
// 80 and alignment 128 in this package; extra padded allocation is safe.
#[repr(C, align(128))]
struct Iter([u8; 128]);
#[repr(C, align(128))]
struct BsonReply([u8; 128]);
#[repr(C, align(8))]
struct DriverError([u8; 512]);
#[repr(C)]
struct Ssl {
    pem_file: S,
    pem_pwd: S,
    ca_file: S,
    ca_dir: S,
    crl_file: S,
    weak_cert_validation: bool,
    allow_invalid_hostname: bool,
    internal: P,
    padding: [P; 6],
}
const _: () = {
    assert!(std::mem::size_of::<Ssl>() == 104);
    assert!(std::mem::offset_of!(Ssl, ca_file) == 16);
    assert!(std::mem::offset_of!(Ssl, weak_cert_validation) == 40);
    assert!(std::mem::offset_of!(Ssl, allow_invalid_hostname) == 41);
};

#[cfg(unix)]
type Libraries = P;
#[cfg(unix)]
fn load_libraries() -> R<Libraries> {
    let p = unsafe {
        libc::dlopen(
            c"libmongoc-1.0.so.0".as_ptr(),
            libc::RTLD_NOW | libc::RTLD_LOCAL,
        )
    };
    if p.is_null() {
        Err(ABI)
    } else {
        Ok(p)
    }
}
#[cfg(windows)]
struct Libraries {
    mongoc: tern_win_private::PrivateLibrary,
    bson: tern_win_private::PrivateLibrary,
}
#[cfg(windows)]
fn load_libraries() -> R<&'static Libraries> {
    static LIBS: std::sync::OnceLock<R<(String, Libraries)>> = std::sync::OnceLock::new();
    let raw = env("TERN_MONGO_DLL")?;
    let result = LIBS.get_or_init(|| {
        let p = std::path::Path::new(&raw);
        let bson = p.parent().ok_or(ABI)?.join("bson-1.0.dll");
        let bson =
            tern_win_private::PrivateLibrary::open(&bson, "bson-1.0.dll").map_err(|_| ABI)?;
        let mongoc =
            tern_win_private::PrivateLibrary::open(p, "mongoc-1.0.dll").map_err(|_| ABI)?;
        Ok((raw.clone(), Libraries { mongoc, bson }))
    });
    match result {
        Ok((path, libs)) if path == &raw => Ok(libs),
        _ => Err(ABI),
    }
}
#[cfg(unix)]
unsafe fn library_symbol(p: P, name: &CStr) -> P {
    unsafe { libc::dlsym(p, name.as_ptr()) }
}
#[cfg(windows)]
unsafe fn library_symbol(p: &Libraries, name: &CStr) -> P {
    if name.to_bytes().starts_with(b"bson_") {
        unsafe { p.bson.symbol(name) }
    } else {
        unsafe { p.mongoc.symbol(name) }
    }
}
macro_rules! api {
    ($($name:ident:$ty:ty),* $(,)?) => {
        struct Api { $($name:$ty,)* }
        impl Api {
            fn load() -> R<&'static Self> {
                #[cfg(windows)]
                {
                    load_libraries()?;
                    static API:std::sync::OnceLock<R<&'static Api>>=std::sync::OnceLock::new();
                    *API.get_or_init(Self::load_once)
                }
                #[cfg(unix)]
                Self::load_once()
            }
            fn load_once() -> R<&'static Self> {
                // SAFETY: fixed operator-provided system soname. Each
                // function symbol and both exact versions checked.
                // Keep shared library/client alive until standalone
                // process exit, avoiding blocking endSessions in teardown.
                unsafe {
                    let p = load_libraries()?;
                    $(let name=CStr::from_bytes_with_nul(concat!(stringify!($name),"\0").as_bytes()).map_err(|_|ABI)?;
                    let $name = library_symbol(p,name);
                    if $name.is_null() { return Err(ABI); }
                    let $name = std::mem::transmute::<P,$ty>($name);)*
                    let api = Self { $($name,)* };
                    if (api.mongoc_get_version)().is_null() || (api.bson_get_version)().is_null()
                       || CStr::from_ptr((api.mongoc_get_version)()).to_bytes() != b"1.30.4"
                       || CStr::from_ptr((api.bson_get_version)()).to_bytes() != b"1.30.4" { return Err(ABI); }
                    #[cfg(windows)]
                    { (api.mongoc_init)(); (api.mongoc_log_set_handler)(Some(quiet),ptr::null_mut()); }
                    Ok(Box::leak(Box::new(api)))
                }
            }
        }
    }
}
api! {
 mongoc_get_version:unsafe extern "C" fn()->S,
 bson_get_version:unsafe extern "C" fn()->S,
 mongoc_init:unsafe extern "C" fn(),
 mongoc_log_set_handler:unsafe extern "C" fn(Option<unsafe extern "C" fn(c_int,S,S,P)>,P),
 mongoc_uri_new:unsafe extern "C" fn(S)->P,
 mongoc_uri_set_username:unsafe extern "C" fn(P,S)->bool,
 mongoc_uri_set_password:unsafe extern "C" fn(P,S)->bool,
 mongoc_uri_set_auth_source:unsafe extern "C" fn(P,S)->bool,
 mongoc_uri_set_auth_mechanism:unsafe extern "C" fn(P,S)->bool,
 mongoc_uri_destroy:unsafe extern "C" fn(P),
 mongoc_client_new_from_uri:unsafe extern "C" fn(P)->P,
 mongoc_client_set_ssl_opts:unsafe extern "C" fn(P,*const Ssl),
 mongoc_client_command_simple:unsafe extern "C" fn(P,S,P,P,*mut BsonReply,*mut DriverError)->bool,
 mongoc_client_get_collection:unsafe extern "C" fn(P,S,S)->P,
 mongoc_collection_destroy:unsafe extern "C" fn(P),
 mongoc_collection_find_with_opts:unsafe extern "C" fn(P,P,P,P)->P,
 mongoc_collection_insert_one:unsafe extern "C" fn(P,P,P,P,*mut DriverError)->bool,
 mongoc_collection_update_one:unsafe extern "C" fn(P,P,P,P,*mut BsonReply,*mut DriverError)->bool,
 mongoc_collection_delete_one:unsafe extern "C" fn(P,P,P,*mut BsonReply,*mut DriverError)->bool,
 mongoc_cursor_next:unsafe extern "C" fn(P,*mut P)->bool,
 mongoc_cursor_error:unsafe extern "C" fn(P,*mut DriverError)->bool,
 mongoc_cursor_destroy:unsafe extern "C" fn(P),
 bson_new:unsafe extern "C" fn()->P,
 bson_destroy:unsafe extern "C" fn(P),
 bson_append_utf8:unsafe extern "C" fn(P,S,c_int,S,c_int)->bool,
 bson_append_int32:unsafe extern "C" fn(P,S,c_int,i32)->bool,
 bson_append_int64:unsafe extern "C" fn(P,S,c_int,i64)->bool,
 bson_append_bool:unsafe extern "C" fn(P,S,c_int,bool)->bool,
 bson_append_document:unsafe extern "C" fn(P,S,c_int,P)->bool,
 bson_append_array:unsafe extern "C" fn(P,S,c_int,P)->bool,
 bson_get_data:unsafe extern "C" fn(P)->*const u8,
 bson_validate:unsafe extern "C" fn(P,c_int,*mut usize)->bool,
 bson_iter_init:unsafe extern "C" fn(*mut Iter,P)->bool,
 bson_iter_next:unsafe extern "C" fn(*mut Iter)->bool,
 bson_iter_key:unsafe extern "C" fn(*const Iter)->S,
 bson_iter_type:unsafe extern "C" fn(*const Iter)->c_int,
 bson_iter_utf8:unsafe extern "C" fn(*const Iter,*mut u32)->S,
 bson_iter_int64:unsafe extern "C" fn(*const Iter)->i64,
 bson_iter_int32:unsafe extern "C" fn(*const Iter)->i32,
 bson_iter_bool:unsafe extern "C" fn(*const Iter)->bool,
}
unsafe extern "C" fn quiet(_: c_int, _: S, _: S, _: P) {}
struct Conn {
    api: &'static Api,
    client: P,
    name: CString,
    // Preserve anchored certificate descriptor for any reconnection
    // handshake; path /proc/self/fd/N is trusted file opened once.
    _ca: PrivateCa,
    _ca_path: CString,
}
thread_local! { static CONN:RefCell<Option<Conn>>=const{RefCell::new(None)}; }
fn connect(name: &str) -> R<Conn> {
    if !cfg!(all(
        any(target_os = "linux", windows),
        target_arch = "x86_64"
    )) || !identifier(name)
        || matches!(name, "admin" | "local" | "config")
        || env("TERN_ALLOW_MONGO")? != name
        || std::env::vars_os().any(|(k, _)| {
            #[cfg(unix)]
            {
                k.as_bytes().starts_with(b"MONGOC_")
                    || k.as_bytes().starts_with(b"MONGODB_")
                    || k.as_bytes().starts_with(b"OPENSSL_")
                    || matches!(
                        k.as_bytes(),
                        b"SSLKEYLOGFILE" | b"SSL_CERT_FILE" | b"SSL_CERT_DIR" | b"SSL_CONF"
                    )
            }
            #[cfg(windows)]
            {
                let k = k.as_encoded_bytes();
                [b"MONGOC_".as_slice(), b"MONGODB_", b"OPENSSL_", b"SSL_"]
                    .iter()
                    .any(|p| {
                        k.get(..p.len())
                            .is_some_and(|head| head.eq_ignore_ascii_case(p))
                    })
                    || k.eq_ignore_ascii_case(b"SSLKEYLOGFILE")
            }
        })
    {
        return Err(BAD);
    }
    let port = env("TERN_MONGO_PORT")?;
    let _ = port
        .parse::<u16>()
        .ok()
        .filter(|p| *p >= 1024 && p.to_string() == port)
        .ok_or(BAD)?;
    let user = env("TERN_MONGO_USER")?;
    if !identifier(&user) || user.eq_ignore_ascii_case("root") {
        return Err(BAD);
    }
    let user = CString::new(user).map_err(|_| BAD)?;
    let pinned_pw = private_file("TERN_MONGO_PASSWORD_FILE", 1025)?;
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
    let ca = private_file("TERN_MONGO_CA_FILE", 65536)?;
    #[cfg(unix)]
    let ca_path = CString::new(format!("/proc/self/fd/{}", ca.as_raw_fd())).map_err(|_| BAD)?;
    #[cfg(windows)]
    let ca_path =
        CString::new(ca.path.to_str().filter(|s| s.is_ascii()).ok_or(BAD)?).map_err(|_| BAD)?;
    let name = CString::new(name).map_err(|_| BAD)?;
    // Only validated decimal port is interpolated, never user/password
    // or a connection string supplied by the program/operator.
    let uri=CString::new(format!("mongodb://127.0.0.1:{port}/?tls=true&directConnection=true&retryReads=false&retryWrites=false&serverSelectionTimeoutMS=1500&connectTimeoutMS=1500&socketTimeoutMS=1500&w=1")).map_err(|_|BAD)?;
    let api = Api::load()?;
    // SAFETY: pinned official ABI, all pointers valid/null as documented.
    let client = unsafe {
        #[cfg(unix)]
        {
            (api.mongoc_init)();
            (api.mongoc_log_set_handler)(Some(quiet), ptr::null_mut());
        }
        let u = (api.mongoc_uri_new)(uri.as_ptr());
        if u.is_null() {
            return Err(CONNECT);
        }
        let valid = (api.mongoc_uri_set_username)(u, user.as_ptr())
            && (api.mongoc_uri_set_password)(u, secret.as_ptr().cast())
            && (api.mongoc_uri_set_auth_source)(u, name.as_ptr())
            && (api.mongoc_uri_set_auth_mechanism)(u, c"SCRAM-SHA-256".as_ptr());
        let c = if valid {
            (api.mongoc_client_new_from_uri)(u)
        } else {
            ptr::null_mut()
        };
        (api.mongoc_uri_destroy)(u);
        if c.is_null() {
            return Err(CONNECT);
        }
        let opt = Ssl {
            pem_file: ptr::null(),
            pem_pwd: ptr::null(),
            ca_file: ca_path.as_ptr(),
            ca_dir: ptr::null(),
            crl_file: ptr::null(),
            weak_cert_validation: false,
            allow_invalid_hostname: false,
            internal: ptr::null_mut(),
            padding: [ptr::null_mut(); 6],
        };
        (api.mongoc_client_set_ssl_opts)(c, &opt);
        c
    };
    drop(secret);
    // Force real authenticated TLS before returning from open.
    let ping = Doc::new(api)?;
    ping.int32(c"ping", 1)?;
    let mut reply = BsonReply([0; 128]);
    let mut error = DriverError([0; 512]);
    let ok = unsafe {
        (api.mongoc_client_command_simple)(
            client,
            name.as_ptr(),
            ping.p,
            ptr::null_mut(),
            &mut reply,
            &mut error,
        )
    };
    if !ok {
        return Err(CONNECT);
    }
    unsafe {
        (api.bson_destroy)((&mut reply as *mut BsonReply).cast());
    }
    Ok(Conn {
        api,
        client,
        name,
        _ca: ca,
        _ca_path: ca_path,
    })
}
struct Doc {
    api: &'static Api,
    p: P,
}
impl Doc {
    fn new(api: &'static Api) -> R<Self> {
        let p = unsafe { (api.bson_new)() };
        if p.is_null() {
            Err(QUERY)
        } else {
            Ok(Self { api, p })
        }
    }
    fn string(&self, k: &CStr, v: &CStr) -> R<()> {
        if unsafe { (self.api.bson_append_utf8)(self.p, k.as_ptr(), -1, v.as_ptr(), -1) } {
            Ok(())
        } else {
            Err(QUERY)
        }
    }
    fn int32(&self, k: &CStr, v: i32) -> R<()> {
        if unsafe { (self.api.bson_append_int32)(self.p, k.as_ptr(), -1, v) } {
            Ok(())
        } else {
            Err(QUERY)
        }
    }
    fn int64(&self, k: &CStr, v: i64) -> R<()> {
        if unsafe { (self.api.bson_append_int64)(self.p, k.as_ptr(), -1, v) } {
            Ok(())
        } else {
            Err(QUERY)
        }
    }
}
impl Doc {
    fn boolean(&self, k: &CStr, v: bool) -> R<()> {
        if unsafe { (self.api.bson_append_bool)(self.p, k.as_ptr(), -1, v) } {
            Ok(())
        } else {
            Err(QUERY)
        }
    }
    fn document(&self, k: &CStr, v: &Doc) -> R<()> {
        if unsafe { (self.api.bson_append_document)(self.p, k.as_ptr(), -1, v.p) } {
            Ok(())
        } else {
            Err(QUERY)
        }
    }
    fn array(&self, k: &CStr, v: &Doc) -> R<()> {
        if unsafe { (self.api.bson_append_array)(self.p, k.as_ptr(), -1, v.p) } {
            Ok(())
        } else {
            Err(QUERY)
        }
    }
    fn scalar(&self, k: &CStr, v: Scalar) -> R<()> {
        match v {
            Scalar::Int(n) => self.int64(k, n),
            Scalar::Bool(b) => self.boolean(k, b),
        }
    }
}
impl Drop for Doc {
    fn drop(&mut self) {
        unsafe { (self.api.bson_destroy)(self.p) }
    }
}
struct Collection {
    api: &'static Api,
    p: P,
}
impl Drop for Collection {
    fn drop(&mut self) {
        unsafe { (self.api.mongoc_collection_destroy)(self.p) }
    }
}
struct Cursor {
    api: &'static Api,
    p: P,
}
impl Drop for Cursor {
    fn drop(&mut self) {
        unsafe { (self.api.mongoc_cursor_destroy)(self.p) }
    }
}
fn collection(c: &Conn, name: &CStr) -> R<Collection> {
    let p =
        unsafe { (c.api.mongoc_client_get_collection)(c.client, c.name.as_ptr(), name.as_ptr()) };
    if p.is_null() {
        Err(QUERY)
    } else {
        Ok(Collection { api: c.api, p })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scalar {
    Int(i64),
    Bool(bool),
}
impl Scalar {
    fn int(self) -> R<i64> {
        match self {
            Self::Int(n) => Ok(n),
            _ => Err(QUERY),
        }
    }
    fn bool_word(self) -> R<i64> {
        match self {
            Self::Bool(b) => Ok(i64::from(b)),
            _ => Err(QUERY),
        }
    }
    fn bson_type(self) -> &'static CStr {
        match self {
            Self::Int(_) => c"long",
            Self::Bool(_) => c"bool",
        }
    }
}
fn scalar_bool(v: i64) -> R<Scalar> {
    match v {
        0 => Ok(Scalar::Bool(false)),
        1 => Ok(Scalar::Bool(true)),
        _ => Err(BAD),
    }
}
fn parse(c: &Conn, doc: P, key: &CStr) -> R<Scalar> {
    if doc.is_null() {
        return Err(QUERY);
    }
    // The library supplies a valid bson_t. Check encoded size before
    // traversing, then strict UTF-8 structure, exact two unique fields.
    let data = unsafe { (c.api.bson_get_data)(doc) };
    if data.is_null() {
        return Err(QUERY);
    }
    let len = u32::from_le(unsafe { ptr::read_unaligned(data.cast::<u32>()) });
    if !(5..=256).contains(&len) || !unsafe { (c.api.bson_validate)(doc, 1, ptr::null_mut()) } {
        return Err(QUERY);
    }
    let mut it = Iter([0; 128]);
    if !unsafe { (c.api.bson_iter_init)(&mut it, doc) } {
        return Err(QUERY);
    }
    let mut id = false;
    let mut val = None;
    while unsafe { (c.api.bson_iter_next)(&mut it) } {
        let field = unsafe { (c.api.bson_iter_key)(&it) };
        if field.is_null() {
            return Err(QUERY);
        }
        let ty = unsafe { (c.api.bson_iter_type)(&it) };
        match unsafe { CStr::from_ptr(field) }.to_bytes() {
            b"_id" if !id && ty == 2 => {
                let mut n = 0;
                let s = unsafe { (c.api.bson_iter_utf8)(&it, &mut n) };
                if s.is_null()
                    || n as usize != key.to_bytes().len()
                    || unsafe { std::slice::from_raw_parts(s.cast::<u8>(), n as usize) }
                        != key.to_bytes()
                {
                    return Err(QUERY);
                }
                id = true;
            }
            b"value" if val.is_none() && ty == 18 => {
                val = Some(Scalar::Int(unsafe { (c.api.bson_iter_int64)(&it) }))
            }
            b"value" if val.is_none() && ty == 8 => {
                val = Some(Scalar::Bool(unsafe { (c.api.bson_iter_bool)(&it) }))
            }
            _ => return Err(QUERY),
        }
    }
    if !id {
        return Err(QUERY);
    }
    val.ok_or(QUERY)
}
fn simple_collation(opts: &Doc) -> R<()> {
    let collation = Doc::new(opts.api)?;
    collation.string(c"locale", c"simple")?;
    opts.document(c"collation", &collation)
}
fn get_scalar(c: &Conn, name: &CStr, key: &CStr) -> R<Option<Scalar>> {
    let coll = collection(c, name)?;
    let filter = Doc::new(c.api)?;
    filter.string(c"_id", key)?;
    let opts = Doc::new(c.api)?;
    opts.int64(c"limit", 2)?;
    opts.int32(c"batchSize", 2)?;
    opts.int32(c"maxTimeMS", 1000)?;
    simple_collation(&opts)?;
    let p = unsafe {
        (c.api.mongoc_collection_find_with_opts)(coll.p, filter.p, opts.p, ptr::null_mut())
    };
    if p.is_null() {
        return Err(QUERY);
    }
    let cur = Cursor { api: c.api, p };
    let mut doc = ptr::null_mut();
    let mut error = DriverError([0; 512]);
    let first = unsafe { (c.api.mongoc_cursor_next)(cur.p, &mut doc) };
    let val = if first {
        Some(parse(c, doc, key)?)
    } else {
        None
    };
    if (first && unsafe { (c.api.mongoc_cursor_next)(cur.p, &mut doc) })
        || unsafe { (c.api.mongoc_cursor_error)(cur.p, &mut error) }
    {
        return Err(QUERY);
    }
    Ok(val)
}
fn get(c: &Conn, name: &CStr, key: &CStr) -> R<Option<i64>> {
    get_scalar(c, name, key)?.map(Scalar::int).transpose()
}
fn write_grant(c: &Conn, delete: bool) -> R<()> {
    if env("TERN_ALLOW_MONGO_WRITE")?.as_bytes() != c.name.to_bytes()
        || (delete && env("TERN_ALLOW_MONGO_DELETE")?.as_bytes() != c.name.to_bytes())
    {
        Err(BAD)
    } else {
        Ok(())
    }
}
fn insert_scalar(c: &Conn, name: &CStr, key: &CStr, value: Scalar) -> R<i64> {
    write_grant(c, false)?;
    let coll = collection(c, name)?;
    let doc = Doc::new(c.api)?;
    doc.string(c"_id", key)?;
    doc.scalar(c"value", value)?;
    let mut error = DriverError([0; 512]);
    if unsafe {
        (c.api.mongoc_collection_insert_one)(
            coll.p,
            doc.p,
            ptr::null_mut(),
            ptr::null_mut(),
            &mut error,
        )
    } {
        Ok(1)
    } else {
        Err(QUERY)
    }
}
fn insert(c: &Conn, name: &CStr, key: &CStr, value: i64) -> R<i64> {
    insert_scalar(c, name, key, Scalar::Int(value))
}
// Native BSON expression builder. Single atomic filter on _id and exact
// BSON value type/value plus exactly two fields. No raw JSON or server
// JavaScript, no upsert, no multi-document selector.
fn compare_filter(c: &Conn, key: &CStr, expected: Scalar) -> R<Doc> {
    let a = c.api;
    let filter = Doc::new(a)?;
    filter.string(c"_id", key)?;
    let ty = Doc::new(a)?;
    ty.string(c"$type", c"$value")?;
    let type_args = Doc::new(a)?;
    type_args.document(c"0", &ty)?;
    type_args.string(c"1", expected.bson_type())?;
    let type_eq = Doc::new(a)?;
    type_eq.array(c"$eq", &type_args)?;
    let value_args = Doc::new(a)?;
    value_args.string(c"0", c"$value")?;
    value_args.scalar(c"1", expected)?;
    let value_eq = Doc::new(a)?;
    value_eq.array(c"$eq", &value_args)?;
    let root = Doc::new(a)?;
    root.string(c"$objectToArray", c"$$ROOT")?;
    let size = Doc::new(a)?;
    size.document(c"$size", &root)?;
    let count_args = Doc::new(a)?;
    count_args.document(c"0", &size)?;
    count_args.int32(c"1", 2)?;
    let count_eq = Doc::new(a)?;
    count_eq.array(c"$eq", &count_args)?;
    let conditions = Doc::new(a)?;
    conditions.document(c"0", &type_eq)?;
    conditions.document(c"1", &value_eq)?;
    conditions.document(c"2", &count_eq)?;
    let expr = Doc::new(a)?;
    expr.array(c"$and", &conditions)?;
    filter.document(c"$expr", &expr)?;
    Ok(filter)
}
fn result_count(c: &Conn, reply: P, update: bool, changed: bool) -> R<i64> {
    let data = unsafe { (c.api.bson_get_data)(reply) };
    if data.is_null() {
        return Err(QUERY);
    }
    let len = u32::from_le(unsafe { ptr::read_unaligned(data.cast::<u32>()) });
    if !(5..=1024).contains(&len) || !unsafe { (c.api.bson_validate)(reply, 1, ptr::null_mut()) } {
        return Err(QUERY);
    }
    let mut it = Iter([0; 128]);
    if !unsafe { (c.api.bson_iter_init)(&mut it, reply) } {
        return Err(QUERY);
    }
    let (mut matched, mut modified, mut upserted, mut deleted) = (None, None, None, None);
    while unsafe { (c.api.bson_iter_next)(&mut it) } {
        let k = unsafe { (c.api.bson_iter_key)(&it) };
        if k.is_null() {
            return Err(QUERY);
        }
        let n = match unsafe { (c.api.bson_iter_type)(&it) } {
            16 => i64::from(unsafe { (c.api.bson_iter_int32)(&it) }),
            18 => unsafe { (c.api.bson_iter_int64)(&it) },
            _ => return Err(QUERY),
        };
        if !(0..=1).contains(&n) {
            return Err(QUERY);
        }
        match unsafe { CStr::from_ptr(k) }.to_bytes() {
            b"matchedCount" if update && matched.is_none() => matched = Some(n),
            b"modifiedCount" if update && modified.is_none() => modified = Some(n),
            b"upsertedCount" if update && upserted.is_none() => upserted = Some(n),
            b"deletedCount" if !update && deleted.is_none() => deleted = Some(n),
            _ => return Err(QUERY),
        }
    }
    if update {
        let (Some(m), Some(n), Some(0)) = (matched, modified, upserted) else {
            return Err(QUERY);
        };
        if n > m || (changed && m != n) {
            return Err(QUERY);
        }
        Ok(m)
    } else {
        deleted.ok_or(QUERY)
    }
}
fn mutate(c: &Conn, name: &CStr, key: &CStr, expected: Scalar, new: Option<Scalar>) -> R<i64> {
    write_grant(c, new.is_none())?;
    let coll = collection(c, name)?;
    let filter = compare_filter(c, key, expected)?;
    let mut reply = BsonReply([0; 128]);
    let mut error = DriverError([0; 512]);
    let ok = if let Some(v) = new {
        let fields = Doc::new(c.api)?;
        fields.scalar(c"value", v)?;
        let update = Doc::new(c.api)?;
        update.document(c"$set", &fields)?;
        let opts = Doc::new(c.api)?;
        opts.boolean(c"upsert", false)?;
        simple_collation(&opts)?;
        unsafe {
            (c.api.mongoc_collection_update_one)(
                coll.p, filter.p, update.p, opts.p, &mut reply, &mut error,
            )
        }
    } else {
        let opts = Doc::new(c.api)?;
        simple_collation(&opts)?;
        unsafe {
            (c.api.mongoc_collection_delete_one)(coll.p, filter.p, opts.p, &mut reply, &mut error)
        }
    };
    if !ok {
        return Err(QUERY);
    } // fail-stop, no retry
    let result = result_count(
        c,
        (&mut reply as *mut BsonReply).cast(),
        new.is_some(),
        new.is_some_and(|v| v != expected),
    );
    unsafe {
        (c.api.bson_destroy)((&mut reply as *mut BsonReply).cast());
    }
    result
}
fn literal(s: S) -> R<&'static CStr> {
    if s.is_null() {
        return Err(BAD);
    }
    // Only called from ABI wrappers with valid static compiler literals.
    let s = unsafe { CStr::from_ptr(s) };
    if s.to_str().ok().is_some_and(identifier) {
        Ok(s)
    } else {
        Err(BAD)
    }
}
/// # Safety
/// Pointer is valid compiler-provided static profile literal.
#[no_mangle]
pub unsafe extern "C" fn tern_db_mongo_open(name: S) -> i64 {
    bounded(|| {
        let name = literal(name)?.to_str().map_err(|_| BAD)?;
        CONN.with(|slot| {
            let mut slot = slot.borrow_mut();
            if slot.is_some() {
                return Err(BAD);
            }
            *slot = Some(connect(name)?);
            Ok(0)
        })
    })
    .unwrap_or_else(|e| stop(e))
}
fn dispatch(name: S, key: S, op: impl FnOnce(&Conn, &CStr, &CStr) -> R<i64>) -> i64 {
    bounded(|| {
        let name = literal(name)?;
        let key = literal(key)?;
        CONN.with(|slot| {
            slot.borrow()
                .as_ref()
                .ok_or("call db.mongo_open first")
                .and_then(|c| op(c, name, key))
        })
    })
    .unwrap_or_else(|e| stop(e))
}
/// # Safety
/// Pointers are valid compiler-provided static collection and key literals.
#[no_mangle]
pub unsafe extern "C" fn tern_db_mongo_get_int(name: S, key: S) -> i64 {
    dispatch(name, key, |c, n, k| get(c, n, k)?.ok_or(QUERY))
}
/// # Safety
/// Pointers are valid compiler-provided static collection and key literals.
#[no_mangle]
pub unsafe extern "C" fn tern_db_mongo_exists(name: S, key: S) -> i64 {
    dispatch(name, key, |c, n, k| {
        Ok(i64::from(get_scalar(c, n, k)?.is_some()))
    })
}
/// # Safety
/// Pointers are valid compiler-provided static collection and key literals.
#[no_mangle]
pub unsafe extern "C" fn tern_db_mongo_insert_int(name: S, key: S, value: i64) -> i64 {
    dispatch(name, key, |c, n, k| insert(c, n, k, value))
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_mongo_get_bool(name: S, key: S) -> i64 {
    dispatch(name, key, |c, n, k| {
        get_scalar(c, n, k)?.ok_or(QUERY)?.bool_word()
    })
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_mongo_insert_bool(name: S, key: S, value: i64) -> i64 {
    dispatch(name, key, |c, n, k| {
        insert_scalar(c, n, k, scalar_bool(value)?)
    })
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_mongo_update_int(
    name: S,
    key: S,
    expected: i64,
    value: i64,
) -> i64 {
    dispatch(name, key, |c, n, k| {
        mutate(c, n, k, Scalar::Int(expected), Some(Scalar::Int(value)))
    })
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_mongo_delete_int(name: S, key: S, expected: i64) -> i64 {
    dispatch(name, key, |c, n, k| {
        mutate(c, n, k, Scalar::Int(expected), None)
    })
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_mongo_update_bool(
    name: S,
    key: S,
    expected: i64,
    value: i64,
) -> i64 {
    dispatch(name, key, |c, n, k| {
        mutate(c, n, k, scalar_bool(expected)?, Some(scalar_bool(value)?))
    })
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_mongo_delete_bool(name: S, key: S, expected: i64) -> i64 {
    dispatch(name, key, |c, n, k| {
        mutate(c, n, k, scalar_bool(expected)?, None)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn watchdog_success_and_failstop() {
        if std::env::var_os("TERN_MONGO_WATCHDOG_TEST").is_some() {
            // Only this specifically spawned test subprocess gets the flag.
            bounded(|| {
                thread::sleep(Duration::from_secs(10));
                Ok(())
            })
            .unwrap();
            panic!("watchdog failed to stop blocked operation");
        }
        assert_eq!(bounded(|| Ok(42)).unwrap(), 42);
        let start = Instant::now();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "tests::watchdog_success_and_failstop"])
            .env("TERN_MONGO_WATCHDOG_TEST", "1")
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(72));
        assert!(start.elapsed() < Duration::from_secs(6));
    }
}
