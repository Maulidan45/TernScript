//! Separate Firestore local emulator and fixed cloud HTTPS transport.
//! No automatic fallback; exact document shape and explicit scope grants.
#[cfg(unix)]
mod private;
#[cfg(windows)]
#[path = "private_windows.rs"]
mod private;
use serde_json::Value;
use std::{
    cell::RefCell,
    ffi::{c_char, c_int, c_long, c_void, CStr, CString},
    io::Read,
    ptr,
};
type P = *mut c_void;
type S = *const c_char;
type R<T> = Result<T, &'static str>;
const BAD: &str = "Firestore configuration or permission denied";
const QUERY: &str = "Firestore request failed or invalid document";
#[cfg(unix)]
const ABI: &str = "Firestore requires libcurl 8.14.1 Linux x86-64";
#[cfg(windows)]
const ABI: &str = "Firestore Windows preview requires official libcurl 8.24.0 x86-64";
#[cfg(unix)]
const CURL_VERSION: &[u8] = b"libcurl/8.14.1 ";
#[cfg(windows)]
const CURL_VERSION: &[u8] = b"libcurl/8.24.0 ";
#[cfg(unix)]
fn library_load() -> R<P> {
    let p = unsafe { libc::dlopen(c"libcurl.so.4".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if p.is_null() {
        Err(ABI)
    } else {
        Ok(p)
    }
}
#[cfg(windows)]
fn library_load() -> R<&'static tern_win_private::PrivateLibrary> {
    use std::sync::OnceLock;
    static DLL: OnceLock<R<(String, tern_win_private::PrivateLibrary)>> = OnceLock::new();
    let path = env("TERN_FIRESTORE_CURL_DLL")?;
    let entry = DLL.get_or_init(|| {
        let lib =
            tern_win_private::PrivateLibrary::open(std::path::Path::new(&path), "libcurl-x64.dll")
                .map_err(|_| ABI)?;
        Ok((path.clone(), lib))
    });
    match entry {
        Ok((p, lib)) if p == &path => Ok(lib),
        _ => Err(ABI),
    }
}
#[cfg(unix)]
unsafe fn library_symbol(p: P, name: &CStr) -> P {
    unsafe { libc::dlsym(p, name.as_ptr()) }
}
#[cfg(windows)]
unsafe fn library_symbol(p: &tern_win_private::PrivateLibrary, name: &CStr) -> P {
    unsafe { p.symbol(name) }
}
const MAX_BODY: usize = 8192;
const MAX_HEADER: usize = 16384;
fn stop(message: &str) -> ! {
    eprintln!("TERN-R0306: {message}");
    std::process::exit(72)
}
fn env(k: &str) -> R<String> {
    std::env::var(k).map_err(|_| BAD)
}
fn identifier(s: &str) -> bool {
    s.len() <= 63
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
fn project(s: &str) -> bool {
    s.starts_with("demo-")
        && (6..=30).contains(&s.len())
        && !s.ends_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
macro_rules! api {
    ($($name:ident:$ty:ty),* $(,)?) => {
        struct Api { $($name:$ty,)* }
        impl Api {
            fn load()->R<&'static Self>{
                #[cfg(windows)]
                {
                    // The first approved driver is pinned for the process;
                    // subsequent opens do not leak handles or call global init again.
                    library_load()?;
                    static API: std::sync::OnceLock<R<&'static Api>> = std::sync::OnceLock::new();
                    *API.get_or_init(Self::load_once)
                }
                #[cfg(unix)]
                Self::load_once()
            }
            fn load_once()->R<&'static Self>{
                // SAFETY: operator-provided fixed system soname, pinned
                // exact version and every required official ABI symbol.
                unsafe {
                    let p=library_load()?;
                    $(let name=CStr::from_bytes_with_nul(concat!(stringify!($name),"\0").as_bytes()).map_err(|_|ABI)?;
                    let $name=library_symbol(p,name);
                    if $name.is_null(){return Err(ABI);}
                    let $name=std::mem::transmute::<P,$ty>($name);)*
                    let api=Self{$($name,)*};
                    let v=(api.curl_version)();
                    if v.is_null()||!CStr::from_ptr(v).to_bytes().starts_with(CURL_VERSION){return Err(ABI);}
                    #[cfg(windows)]
                    if !CStr::from_ptr(v).to_bytes().split(|b|*b==b' ').any(|component|component==b"LibreSSL/4.4.1"){return Err(ABI);}
                    if (api.curl_global_init)(3)!=0{return Err(ABI);}
                    Ok(Box::leak(Box::new(api)))
                }
            }
        }
    }
}
api! {
 curl_version:unsafe extern "C" fn()->S,
 curl_global_init:unsafe extern "C" fn(c_long)->c_int,
 curl_easy_init:unsafe extern "C" fn()->P,
 curl_easy_cleanup:unsafe extern "C" fn(P),
 curl_easy_setopt:unsafe extern "C" fn(P,c_int,...)->c_int,
 curl_easy_getinfo:unsafe extern "C" fn(P,c_int,...)->c_int,
 curl_easy_perform:unsafe extern "C" fn(P)->c_int,
 curl_slist_append:unsafe extern "C" fn(P,S)->P,
 curl_slist_free_all:unsafe extern "C" fn(P),
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Auth {
    FirebaseId,
    IamOAuth,
}
impl Auth {
    fn parse(s: &str) -> R<Self> {
        match s {
            "firebase_id" => Ok(Self::FirebaseId),
            "iam_oauth" => Ok(Self::IamOAuth),
            _ => Err(BAD),
        }
    }
}
enum Target {
    Emulator { port: u16 },
    Cloud { auth: Auth, token_path: String },
}
struct Conn {
    api: &'static Api,
    project: String,
    target: Target,
    #[cfg(test)]
    fixture: Option<Fixture>,
}
// Exists only in cfg(test) Rust test binary. Never sourced from release
// environment/manifest, never compiled into native user applications.
#[cfg(test)]
struct Fixture {
    port: u16,
    ca: CString,
    resolve: CString,
    #[cfg(windows)]
    test_ca: bool,
}
thread_local! {static CONN:RefCell<Option<Conn>>=const{RefCell::new(None)};}
fn open(name: &str) -> R<Conn> {
    if !cfg!(all(
        any(target_os = "linux", windows),
        target_arch = "x86_64"
    )) || !project(name)
        || env("TERN_FIRESTORE_EMULATOR")? != "1"
        || env("TERN_ALLOW_FIRESTORE_EMULATOR")? != name
    {
        return Err(BAD);
    }
    let raw = env("TERN_FIRESTORE_PORT")?;
    let port = raw
        .parse::<u16>()
        .ok()
        .filter(|p| *p >= 1024 && p.to_string() == raw)
        .ok_or(BAD)?;
    Ok(Conn {
        api: Api::load()?,
        project: name.to_owned(),
        target: Target::Emulator { port },
        #[cfg(test)]
        fixture: None,
    })
}
fn cloud_project(s: &str) -> bool {
    !s.starts_with("demo-")
        && (6..=30).contains(&s.len())
        && s.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && !s.ends_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
// Strict, small base64url decoder for *untrusted* local JWT metadata.
// Never verify or trust user identity here: the cloud service owns
// cryptographic signature validation and authorization.
fn jwt_json(seg: &[u8]) -> Option<Value> {
    if seg.is_empty() || seg.len() % 4 == 1 || seg.len() > 8192 {
        return None;
    }
    let mut bytes = zeroize::Zeroizing::new(Vec::with_capacity(seg.len() * 3 / 4));
    let (mut acc, mut bits) = (0u32, 0u32);
    for b in seg {
        let digit = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(digit);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    if acc != 0 {
        return None;
    }
    tern_json_core::strict_value(&bytes)
}
fn token_metadata_ok(token: &[u8], auth: Auth, project: &str) -> bool {
    let parts = token.split(|b| *b == b'.').collect::<Vec<_>>();
    if auth == Auth::IamOAuth {
        // Refuse a recognizably Firebase-ID JWT in the IAM mode; opaque
        // OAuth tokens still require actual Google-side verification.
        return !(parts.len() == 3
            && jwt_json(parts[1])
                .and_then(|p| p.get("iss").and_then(Value::as_str).map(str::to_owned))
                .is_some_and(|iss| iss.starts_with("https://securetoken.google.com/")));
    }
    if parts.len() != 3
        || parts.iter().any(|p| {
            p.is_empty()
                || p.len() % 4 == 1
                || !p
                    .iter()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_'))
        })
    {
        return false;
    }
    let Some(h) = jwt_json(parts[0]) else {
        return false;
    };
    let Some(p) = jwt_json(parts[1]) else {
        return false;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok());
    let (Some(now), Some(exp), Some(iat), Some(auth_time)) = (
        now,
        p.get("exp").and_then(Value::as_i64),
        p.get("iat").and_then(Value::as_i64),
        p.get("auth_time").and_then(Value::as_i64),
    ) else {
        return false;
    };
    h.get("alg").and_then(Value::as_str) == Some("RS256")
        && h.get("kid")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty() && s.len() <= 128)
        && p.get("aud").and_then(Value::as_str) == Some(project)
        && p.get("iss").and_then(Value::as_str)
            == Some(format!("https://securetoken.google.com/{project}").as_str())
        && p.get("sub")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty() && s.len() <= 128)
        && exp > now
        && (0..=now).contains(&iat)
        && (0..=now).contains(&auth_time)
        && exp > iat
}
fn token_header(path: &str, auth: Auth, project: &str) -> R<zeroize::Zeroizing<Vec<u8>>> {
    let pinned = private::private_file(path, 8193)?;
    #[cfg(unix)]
    let f = &pinned;
    #[cfg(windows)]
    let f = &pinned.file;
    let expected = f.metadata().map_err(|_| BAD)?.len();
    let mut token = zeroize::Zeroizing::new(Vec::with_capacity(8194));
    f.take(8194).read_to_end(&mut token).map_err(|_| BAD)?;
    if token.len() as u64 != expected || token.len() > 8193 {
        return Err(BAD);
    }
    if token.last() == Some(&b'\n') {
        token.pop();
    }
    if token.is_empty() || token.len() > 8192 || token.eq_ignore_ascii_case(b"owner") {
        return Err(BAD);
    }
    // RFC 6750 b64token surface, no spaces, controls or header injection.
    let mut padding = false;
    for b in token.iter() {
        if *b == b'=' {
            padding = true;
        } else if padding
            || !(b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.' | b'~' | b'+' | b'/'))
        {
            return Err(BAD);
        }
    }
    if token[0] == b'=' {
        return Err(BAD);
    }
    // Reject malformed/wrong-project/expired metadata and obvious mode
    // mixups before sending; this is not cryptographic verification.
    if !token_metadata_ok(&token, auth, project) {
        return Err(BAD);
    }
    let mut header = zeroize::Zeroizing::new(Vec::with_capacity(23 + token.len()));
    header.extend_from_slice(b"Authorization: Bearer ");
    header.extend_from_slice(&token);
    header.push(0);
    Ok(header)
}
fn open_cloud(name: &str, mode: &str) -> R<Conn> {
    let auth = Auth::parse(mode)?;
    if !cfg!(all(
        any(target_os = "linux", windows),
        target_arch = "x86_64"
    )) || !cloud_project(name)
        || env("TERN_FIRESTORE_CLOUD")? != "1"
        || env("TERN_ALLOW_FIRESTORE_CLOUD")? != name
        || env("TERN_FIRESTORE_CLOUD_AUTH")? != mode
        || std::env::vars_os().any(|(k, _)| {
            let k = k.as_encoded_bytes();
            #[cfg(unix)]
            {
                k.starts_with(b"OPENSSL_")
                    || k.starts_with(b"SSL_")
                    || k == b"SSLKEYLOGFILE"
                    || k == b"CURL_CA_BUNDLE"
                    || k == b"CURL_SSL_BACKEND"
            }
            #[cfg(windows)]
            {
                [b"OPENSSL_".as_slice(), b"SSL_"]
                    .iter()
                    .any(|p| k.get(..p.len()).is_some_and(|h| h.eq_ignore_ascii_case(p)))
                    || [
                        b"SSLKEYLOGFILE".as_slice(),
                        b"CURL_CA_BUNDLE",
                        b"CURL_SSL_BACKEND",
                    ]
                    .iter()
                    .any(|p| k.eq_ignore_ascii_case(p))
            }
        })
    {
        return Err(BAD);
    }
    let path = env("TERN_FIRESTORE_TOKEN_FILE")?;
    // Fail early on invalid permissions or token shape, no connection at open.
    drop(token_header(&path, auth, name)?);
    Ok(Conn {
        api: Api::load()?,
        project: name.to_owned(),
        target: Target::Cloud {
            auth,
            token_path: path,
        },
        #[cfg(test)]
        fixture: None,
    })
}
struct Handle {
    api: &'static Api,
    p: P,
    headers: P,
    #[cfg(test)]
    resolve: P,
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            (self.api.curl_easy_cleanup)(self.p);
            (self.api.curl_slist_free_all)(self.headers);
            #[cfg(test)]
            (self.api.curl_slist_free_all)(self.resolve);
        }
    }
}
impl Handle {
    fn new(api: &'static Api, auth: &CStr) -> R<Self> {
        let p = unsafe { (api.curl_easy_init)() };
        if p.is_null() {
            return Err(QUERY);
        }
        let mut h = Self {
            api,
            p,
            headers: ptr::null_mut(),
            #[cfg(test)]
            resolve: ptr::null_mut(),
        };
        // "owner" is a special LOCAL emulator admin bypass only, not
        // a Firebase production access token. No credential inputs.
        for header in [
            auth,
            c"Accept: application/json",
            c"Content-Type: application/json",
            c"Expect:",
        ] {
            let list = unsafe { (api.curl_slist_append)(h.headers, header.as_ptr()) };
            if list.is_null() {
                return Err(QUERY);
            }
            h.headers = list;
        }
        Ok(h)
    }
    fn long(&self, opt: c_int, value: c_long) -> R<()> {
        if unsafe { (self.api.curl_easy_setopt)(self.p, opt, value) } == 0 {
            Ok(())
        } else {
            Err(QUERY)
        }
    }
    fn string(&self, opt: c_int, value: &CStr) -> R<()> {
        if unsafe { (self.api.curl_easy_setopt)(self.p, opt, value.as_ptr()) } == 0 {
            Ok(())
        } else {
            Err(QUERY)
        }
    }
    fn pointer(&self, opt: c_int, value: P) -> R<()> {
        if unsafe { (self.api.curl_easy_setopt)(self.p, opt, value) } == 0 {
            Ok(())
        } else {
            Err(QUERY)
        }
    }
    fn offset(&self, opt: c_int, value: i64) -> R<()> {
        if unsafe { (self.api.curl_easy_setopt)(self.p, opt, value) } == 0 {
            Ok(())
        } else {
            Err(QUERY)
        }
    }
    fn callback(
        &self,
        opt: c_int,
        fun: unsafe extern "C" fn(P, usize, usize, P) -> usize,
    ) -> R<()> {
        if unsafe { (self.api.curl_easy_setopt)(self.p, opt, fun) } == 0 {
            Ok(())
        } else {
            Err(QUERY)
        }
    }
}
#[derive(Default)]
struct Receive {
    body: Vec<u8>,
    headers: usize,
}
unsafe extern "C" fn body(data: P, size: usize, count: usize, ctx: P) -> usize {
    let Some(n) = size.checked_mul(count) else {
        return 0;
    };
    if n == 0 {
        return 0;
    }
    if data.is_null() || ctx.is_null() {
        return 0;
    }
    let r = unsafe { &mut *ctx.cast::<Receive>() };
    if n > MAX_BODY.saturating_sub(r.body.len()) {
        return 0;
    }
    r.body
        .extend_from_slice(unsafe { std::slice::from_raw_parts(data.cast::<u8>(), n) });
    n
}
unsafe extern "C" fn headers(_data: P, size: usize, count: usize, ctx: P) -> usize {
    let Some(n) = size.checked_mul(count) else {
        return 0;
    };
    if ctx.is_null() {
        return 0;
    }
    let r = unsafe { &mut *ctx.cast::<Receive>() };
    if n > MAX_HEADER.saturating_sub(r.headers) {
        return 0;
    }
    r.headers += n;
    n
}
fn resource(c: &Conn, coll: &str, key: &str) -> String {
    format!(
        "projects/{}/databases/(default)/documents/{coll}/{key}",
        c.project
    )
}
fn cloud_base(c: &Conn) -> String {
    #[cfg(test)]
    if let Some(f) = &c.fixture {
        return format!("https://firestore.googleapis.com:{}", f.port);
    }
    let _ = c;
    "https://firestore.googleapis.com".to_owned()
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scalar {
    Int(i64),
    Bool(bool),
}
impl Scalar {
    fn field(self) -> Value {
        match self {
            Self::Int(v) => serde_json::json!({"integerValue":v.to_string()}),
            Self::Bool(v) => serde_json::json!({"booleanValue":v}),
        }
    }
    fn payload(self) -> String {
        serde_json::json!({"fields":{"value":self.field()}}).to_string()
    }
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
}
enum Operation<'a> {
    Read,
    Insert(Scalar),
    Update(Scalar, &'a str),
    Delete(&'a str),
}
fn deadline() -> std::time::Instant {
    std::time::Instant::now() + std::time::Duration::from_secs(3)
}
fn request(
    c: &Conn,
    coll: &str,
    key: &str,
    op: Operation<'_>,
    end: std::time::Instant,
) -> R<(c_long, Value)> {
    // Project and identifiers validated before full path construction.
    // Production URL fixed. Timestamp is validated before encoding,
    // and only exact updateTime (not arbitrary query text) is accepted.
    let base = match &c.target {
        Target::Emulator { port } => format!("http://127.0.0.1:{port}"),
        Target::Cloud { .. } => cloud_base(c),
    };
    let path = format!("{base}/v1/{}", resource(c, coll, key));
    let commit = format!(
        "{base}/v1/projects/{}/databases/(default)/documents:commit",
        c.project
    );
    let (url, payload) = match op {
        Operation::Read => (path, None),
        Operation::Insert(v) => (
            format!(
                "{base}/v1/projects/{}/databases/(default)/documents/{coll}?documentId={key}",
                c.project
            ),
            Some(v.payload()),
        ),
        Operation::Update(v, t) => {
            if !valid_timestamp(t) {
                return Err(QUERY);
            }
            // Single-write Commit JSON carries the exact updateTime.
            // Verified emulator 1.19.8 mishandles REST query-string
            // updateTime (base version 0); never weaken to exists=true.
            let body = serde_json::json!({"writes":[{"update":{"name":resource(c,coll,key),"fields":{"value":v.field()}},"updateMask":{"fieldPaths":["value"]},"currentDocument":{"updateTime":t}}]});
            (commit, Some(body.to_string()))
        }
        Operation::Delete(t) => {
            if !valid_timestamp(t) {
                return Err(QUERY);
            }
            let body = serde_json::json!({"writes":[{"delete":resource(c,coll,key),"currentDocument":{"updateTime":t}}]});
            (commit, Some(body.to_string()))
        }
    };
    let url = CString::new(url).map_err(|_| BAD)?;
    let cloud = matches!(&c.target, Target::Cloud { .. });
    // New token read for every operation permits operator atomic refresh;
    // no raw secret in env, source, command line or diagnostic.
    let header = match &c.target {
        Target::Cloud { auth, token_path } => Some(token_header(token_path, *auth, &c.project)?),
        Target::Emulator { .. } => None,
    };
    let authorization = match &header {
        Some(z) => CStr::from_bytes_with_nul(z).map_err(|_| BAD)?,
        None => c"Authorization: Bearer owner",
    };
    let mut recv = Receive::default();
    #[allow(unused_mut)]
    let mut h = Handle::new(c.api, authorization)?;
    // Option constants and types independently checked against pinned
    // system curl/curl.h in tests/firestore_curl_abi_probe.c.
    h.string(10002, &url)?; // URL
    let protocol = if cloud { c"https" } else { c"http" };
    h.string(10318, protocol)?;
    h.string(10319, protocol)?;
    if cloud {
        // TLS >=1.2; peer and exact host validation, trusted system CA.
        h.long(64, 1)?;
        h.long(81, 2)?;
        h.long(32, 6)?;
        #[cfg(unix)]
        h.string(10065, c"/etc/ssl/certs/ca-certificates.crt")?;
        #[cfg(windows)]
        {
            // Official LibreSSL-backed curl supports native Windows trust.
            // Explicitly disable bundled/configured CA file/directory search.
            // CURLSSLOPT_NATIVE_CA = 1<<4, CURLOPT_SSL_OPTIONS = 216.
            h.long(216, 16)?;
            h.pointer(10065, ptr::null_mut())?;
            h.pointer(10097, ptr::null_mut())?;
        }
        #[cfg(test)]
        if let Some(f) = &c.fixture {
            #[cfg(windows)]
            if f.test_ca {
                // Explicit synthetic fixture CA only, test binary.
                h.long(216, 0)?;
                h.string(10065, &f.ca)?;
            }
            #[cfg(unix)]
            h.string(10065, &f.ca)?;
            let list = unsafe { (c.api.curl_slist_append)(ptr::null_mut(), f.resolve.as_ptr()) };
            if list.is_null() {
                return Err(QUERY);
            }
            h.resolve = list;
            h.pointer(10203, h.resolve)?;
        }
    }
    h.long(52, 0)?;
    h.long(68, 0)?; // no redirects
    h.string(10004, c"")?;
    h.string(10177, c"*")?; // never proxy
    h.long(51, 0)?; // ignore netrc
    h.long(84, 2)?; // HTTP/1.1
    h.long(99, 1)?; // NOSIGNAL
    let remaining = end
        .saturating_duration_since(std::time::Instant::now())
        .as_millis();
    if remaining == 0 {
        return Err(QUERY);
    }
    let millis = remaining.min(3000) as c_long;
    h.long(156, millis.min(1000))?;
    h.long(155, millis)?; // total across GET + conditional mutation
    h.offset(30117, MAX_BODY as i64)?; // MAXFILESIZE_LARGE
    h.pointer(10023, h.headers)?;
    let recv_ptr = ptr::addr_of_mut!(recv).cast();
    h.callback(20011, body)?;
    h.pointer(10001, recv_ptr)?;
    h.callback(20079, headers)?;
    h.pointer(10029, recv_ptr)?;
    if let Some(ref text) = payload {
        h.long(47, 1)?; // POST
        h.offset(30120, text.len() as i64)?;
        h.pointer(10015, text.as_ptr().cast_mut().cast())?;
    } else {
        h.long(80, 1)?;
    }

    if unsafe { (c.api.curl_easy_perform)(h.p) } != 0 {
        return Err(QUERY);
    }
    let mut status = 0 as c_long;
    let mut content: S = ptr::null();
    if unsafe { (c.api.curl_easy_getinfo)(h.p, 2097154, &mut status as *mut c_long) } != 0
        || unsafe { (c.api.curl_easy_getinfo)(h.p, 1048594, &mut content as *mut S) } != 0
        || content.is_null()
    {
        return Err(QUERY);
    }
    let ct = unsafe { CStr::from_ptr(content) }
        .to_str()
        .map_err(|_| QUERY)?;
    if !ct
        .split(';')
        .next()
        .is_some_and(|t| t.trim().eq_ignore_ascii_case("application/json"))
    {
        return Err(QUERY);
    }
    drop(h);
    let value = tern_json_core::strict_value(&recv.body).ok_or(QUERY)?;
    Ok((status, value))
}
fn valid_timestamp(s: &str) -> bool {
    // Official Firestore Z-normalized output uses 0,3,6,9 fractional digits.
    if !matches!(s.len(), 20 | 24 | 27 | 30) || !s.ends_with('Z') {
        return false;
    }
    let b = s.as_bytes();
    for (i, x) in b.iter().enumerate() {
        let ok = match i {
            4 | 7 => *x == b'-',
            10 => *x == b'T',
            13 | 16 => *x == b':',
            19 if b.len() > 20 => *x == b'.',
            i if i == b.len() - 1 => *x == b'Z',
            _ => x.is_ascii_digit(),
        };
        if !ok {
            return false;
        }
    }
    let y = s[..4].parse::<u32>().unwrap_or(0);
    let m = s[5..7].parse::<u32>().unwrap_or(0);
    let d = s[8..10].parse::<u32>().unwrap_or(0);
    let h = s[11..13].parse::<u32>().unwrap_or(99);
    let min = s[14..16].parse::<u32>().unwrap_or(99);
    let sec = s[17..19].parse::<u32>().unwrap_or(99);
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    y > 0 && (1..=days).contains(&d) && h <= 23 && min <= 59 && sec <= 59
}
struct Record {
    value: Scalar,
    update_time: String,
}
fn parse_document(c: &Conn, coll: &str, key: &str, v: &Value) -> R<Record> {
    let o = v.as_object().ok_or(QUERY)?;
    if o.len() != 4
        || o.get("name").and_then(Value::as_str) != Some(resource(c, coll, key).as_str())
        || !o
            .get("createTime")
            .and_then(Value::as_str)
            .is_some_and(valid_timestamp)
    {
        return Err(QUERY);
    }
    let update_time = o
        .get("updateTime")
        .and_then(Value::as_str)
        .filter(|t| valid_timestamp(t))
        .ok_or(QUERY)?;
    let fields = o.get("fields").and_then(Value::as_object).ok_or(QUERY)?;
    let field = fields
        .get("value")
        .and_then(Value::as_object)
        .ok_or(QUERY)?;
    if fields.len() != 1 || field.len() != 1 {
        return Err(QUERY);
    }
    let value = if let Some(s) = field.get("integerValue").and_then(Value::as_str) {
        if s.len() > 20 {
            return Err(QUERY);
        }
        let n = s.parse::<i64>().map_err(|_| QUERY)?;
        if n.to_string() != s {
            return Err(QUERY);
        }
        Scalar::Int(n)
    } else if let Some(b) = field.get("booleanValue").and_then(Value::as_bool) {
        Scalar::Bool(b)
    } else {
        return Err(QUERY);
    };
    Ok(Record {
        value,
        update_time: update_time.to_owned(),
    })
}
fn error_status(v: &Value, code: c_long, status: &str) -> bool {
    #[cfg(windows)]
    let code_i64 = i64::from(code);
    #[cfg(unix)]
    let code_i64 = code;
    let Some(o) = v.as_object() else { return false };
    let Some(e) = o.get("error").and_then(Value::as_object) else {
        return false;
    };
    o.len() == 1
        && e.len() == 3
        && e.get("code").and_then(Value::as_i64) == Some(code_i64)
        && e.get("status").and_then(Value::as_str) == Some(status)
        && e.get("message").and_then(Value::as_str).is_some()
}
fn not_found(v: &Value) -> bool {
    error_status(v, 404, "NOT_FOUND")
}
fn get_record(c: &Conn, coll: &str, key: &str, end: std::time::Instant) -> R<Option<Record>> {
    let (status, v) = request(c, coll, key, Operation::Read, end)?;
    match status {
        200 => parse_document(c, coll, key, &v).map(Some),
        404 if not_found(&v) => Ok(None),
        _ => Err(QUERY),
    }
}
fn get(c: &Conn, coll: &str, key: &str) -> R<Option<i64>> {
    get_record(c, coll, key, deadline())?
        .map(|r| r.value.int())
        .transpose()
}
fn write_grant(c: &Conn, delete: bool) -> R<()> {
    let (write, del) = if matches!(&c.target, Target::Cloud { .. }) {
        (
            "TERN_ALLOW_FIRESTORE_CLOUD_WRITE",
            "TERN_ALLOW_FIRESTORE_CLOUD_DELETE",
        )
    } else {
        ("TERN_ALLOW_FIRESTORE_WRITE", "TERN_ALLOW_FIRESTORE_DELETE")
    };
    if env(write)? != c.project || (delete && env(del)? != c.project) {
        return Err(BAD);
    }
    Ok(())
}
fn insert_scalar(c: &Conn, coll: &str, key: &str, value: Scalar) -> R<i64> {
    write_grant(c, false)?;
    let (status, v) = request(c, coll, key, Operation::Insert(value), deadline())?;
    if status == 200 && parse_document(c, coll, key, &v)?.value == value {
        Ok(1)
    } else {
        Err(QUERY)
    }
}
fn insert(c: &Conn, coll: &str, key: &str, value: i64) -> R<i64> {
    insert_scalar(c, coll, key, Scalar::Int(value))
}
fn mutate(c: &Conn, coll: &str, key: &str, expected: Scalar, new: Option<Scalar>) -> R<i64> {
    write_grant(c, new.is_none())?; // prior to even reading document
    let end = deadline();
    let Some(old) = get_record(c, coll, key, end)? else {
        return Ok(0);
    };
    if old.value != expected {
        return Ok(0);
    }
    let op = match new {
        Some(v) => Operation::Update(v, &old.update_time),
        None => Operation::Delete(&old.update_time),
    };
    let (status, response) = request(c, coll, key, op, end)?;
    // Only structured missing or precise failed precondition is a
    // benign lost compare-and-swap. Other errors/unknown commit fail-stop.
    if status == 404 && not_found(&response)
        || matches!(status, 400 | 412) && error_status(&response, status, "FAILED_PRECONDITION")
    {
        return Ok(0);
    }
    if status != 200 || !commit_ack(&response, new.is_some()) {
        return Err(QUERY);
    }
    Ok(1)
}
fn commit_ack(v: &Value, update: bool) -> bool {
    let Some(o) = v.as_object() else {
        return false;
    };
    if o.len() != 2
        || !o
            .get("commitTime")
            .and_then(Value::as_str)
            .is_some_and(valid_timestamp)
    {
        return false;
    }
    let Some(writes) = o.get("writeResults").and_then(Value::as_array) else {
        return false;
    };
    if writes.len() != 1 {
        return false;
    }
    let Some(r) = writes[0].as_object() else {
        return false;
    };
    if update {
        r.len() == 1
            && r.get("updateTime")
                .and_then(Value::as_str)
                .is_some_and(valid_timestamp)
    } else {
        r.is_empty()
    }
}
fn scalar_bool(v: i64) -> R<Scalar> {
    match v {
        0 => Ok(Scalar::Bool(false)),
        1 => Ok(Scalar::Bool(true)),
        _ => Err(BAD),
    }
}
fn literal(s: S) -> R<&'static str> {
    if s.is_null() {
        return Err(BAD);
    }
    unsafe { CStr::from_ptr(s) }.to_str().map_err(|_| BAD)
}
/// # Safety
/// Pointer valid compiler-provided static project string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_open(name: S) -> i64 {
    CONN.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_some() {
            return Err(BAD);
        }
        *slot = Some(open(literal(name)?)?);
        Ok(0)
    })
    .unwrap_or_else(|e| stop(e))
}
fn dispatch(
    coll: S,
    key: S,
    want_cloud: bool,
    op: impl FnOnce(&Conn, &str, &str) -> R<i64>,
) -> i64 {
    dispatch_result(coll, key, want_cloud, op).unwrap_or_else(|e| stop(e))
}
fn dispatch_result<T>(
    coll: S,
    key: S,
    want_cloud: bool,
    op: impl FnOnce(&Conn, &str, &str) -> R<T>,
) -> R<T> {
    (|| {
        let coll = literal(coll)?;
        let key = literal(key)?;
        if !identifier(coll) || !identifier(key) {
            return Err(BAD);
        }
        CONN.with(|slot| {
            slot.borrow()
                .as_ref()
                .ok_or("call db.firestore_open first")
                .and_then(|c| {
                    if matches!(&c.target, Target::Cloud { .. }) != want_cloud {
                        Err(BAD)
                    } else {
                        op(c, coll, key)
                    }
                })
        })
    })()
}
/// Nonfatal local emulator read. Status: 0=success, 1=missing, 2=unavailable/invalid.
/// # Safety
/// Inputs are valid static strings; out is writable i64 from compiler.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_try_get_int(coll: S, key: S, out: *mut i64) -> i64 {
    if out.is_null() {
        return 2;
    }
    unsafe {
        *out = 0;
    }
    match dispatch_result(coll, key, false, get) {
        Ok(Some(value)) => {
            unsafe {
                *out = value;
            }
            0
        }
        Ok(None) => 1,
        Err(_) => 2,
    }
}
/// # Safety
/// Pointers valid compiler-provided static collection and key strings.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_get_int(coll: S, key: S) -> i64 {
    dispatch(coll, key, false, |c, n, k| get(c, n, k)?.ok_or(QUERY))
}
/// # Safety
/// Pointers valid compiler-provided static collection and key strings.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_exists(coll: S, key: S) -> i64 {
    dispatch(coll, key, false, |c, n, k| {
        Ok(i64::from(get_record(c, n, k, deadline())?.is_some()))
    })
}
/// # Safety
/// Pointers valid compiler-provided static collection and key strings.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_insert_int(coll: S, key: S, value: i64) -> i64 {
    dispatch(coll, key, false, |c, n, k| insert(c, n, k, value))
}

/// # Safety
/// Pointers valid compiler-provided static project and auth mode.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_cloud_open(name: S, mode: S) -> i64 {
    CONN.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_some() {
            return Err(BAD);
        }
        *slot = Some(open_cloud(literal(name)?, literal(mode)?)?);
        Ok(0)
    })
    .unwrap_or_else(|e| stop(e))
}
/// Nonfatal cloud read: 0=success, 1=missing, 2=unavailable/invalid.
/// # Safety
/// Inputs are valid compiler-provided static strings; out is writable i64.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_cloud_try_get_int(
    coll: S,
    key: S,
    out: *mut i64,
) -> i64 {
    if out.is_null() {
        return 2;
    }
    unsafe {
        *out = 0;
    }
    match dispatch_result(coll, key, true, get) {
        Ok(Some(value)) => {
            unsafe {
                *out = value;
            }
            0
        }
        Ok(None) => 1,
        Err(_) => 2,
    }
}
/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_cloud_get_int(coll: S, key: S) -> i64 {
    dispatch(coll, key, true, |c, n, k| get(c, n, k)?.ok_or(QUERY))
}
/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_cloud_exists(coll: S, key: S) -> i64 {
    dispatch(coll, key, true, |c, n, k| {
        Ok(i64::from(get_record(c, n, k, deadline())?.is_some()))
    })
}
/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_cloud_insert_int(coll: S, key: S, value: i64) -> i64 {
    dispatch(coll, key, true, |c, n, k| insert(c, n, k, value))
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_get_bool(coll: S, key: S) -> i64 {
    dispatch(coll, key, false, |c, n, k| {
        get_record(c, n, k, deadline())?
            .ok_or(QUERY)?
            .value
            .bool_word()
    })
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_insert_bool(coll: S, key: S, value: i64) -> i64 {
    dispatch(coll, key, false, |c, n, k| {
        insert_scalar(c, n, k, scalar_bool(value)?)
    })
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_update_int(
    coll: S,
    key: S,
    expected: i64,
    value: i64,
) -> i64 {
    dispatch(coll, key, false, |c, n, k| {
        mutate(c, n, k, Scalar::Int(expected), Some(Scalar::Int(value)))
    })
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_delete_int(coll: S, key: S, expected: i64) -> i64 {
    dispatch(coll, key, false, |c, n, k| {
        mutate(c, n, k, Scalar::Int(expected), None)
    })
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_update_bool(
    coll: S,
    key: S,
    expected: i64,
    value: i64,
) -> i64 {
    dispatch(coll, key, false, |c, n, k| {
        mutate(c, n, k, scalar_bool(expected)?, Some(scalar_bool(value)?))
    })
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_delete_bool(coll: S, key: S, expected: i64) -> i64 {
    dispatch(coll, key, false, |c, n, k| {
        mutate(c, n, k, scalar_bool(expected)?, None)
    })
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_cloud_get_bool(coll: S, key: S) -> i64 {
    dispatch(coll, key, true, |c, n, k| {
        get_record(c, n, k, deadline())?
            .ok_or(QUERY)?
            .value
            .bool_word()
    })
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_cloud_insert_bool(coll: S, key: S, value: i64) -> i64 {
    dispatch(coll, key, true, |c, n, k| {
        insert_scalar(c, n, k, scalar_bool(value)?)
    })
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_cloud_update_int(
    coll: S,
    key: S,
    expected: i64,
    value: i64,
) -> i64 {
    dispatch(coll, key, true, |c, n, k| {
        mutate(c, n, k, Scalar::Int(expected), Some(Scalar::Int(value)))
    })
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_cloud_delete_int(coll: S, key: S, expected: i64) -> i64 {
    dispatch(coll, key, true, |c, n, k| {
        mutate(c, n, k, Scalar::Int(expected), None)
    })
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_cloud_update_bool(
    coll: S,
    key: S,
    expected: i64,
    value: i64,
) -> i64 {
    dispatch(coll, key, true, |c, n, k| {
        mutate(c, n, k, scalar_bool(expected)?, Some(scalar_bool(value)?))
    })
}

/// # Safety
/// Pointers valid compiler-provided static collection and key.
#[no_mangle]
pub unsafe extern "C" fn tern_db_firestore_cloud_delete_bool(
    coll: S,
    key: S,
    expected: i64,
) -> i64 {
    dispatch(coll, key, true, |c, n, k| {
        mutate(c, n, k, scalar_bool(expected)?, None)
    })
}

#[cfg(test)]
mod cloud_tests;
