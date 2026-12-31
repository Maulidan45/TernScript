//! Strict, bounded, single-request loopback HTTP transport for typed contracts.
//! Optional TLS and bounded parallel transport; no keep-alive, pipelining or chunking.
//! No raw request storage reaches
//! TernScript. The legacy routes share this bounded development transport.
use super::{
    admission::{configuration, user_configuration, FuelScope},
    auth::{Bearer, Principal, Users},
    shutdown::{self, Graceful},
    transport::{tls_config, Transport},
};
use serde::Serialize;
use serde_json::Value;
use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    collections::BTreeMap,
    ffi::{c_char, CStr},
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};
use tern_json_core::strict_value;
const MAX_HEADER: usize = 8192;
const MAX_BODY: usize = 16384;
const MAX_JSON: usize = 65536;
const REQUEST_DEADLINE: Duration = Duration::from_secs(3);
const IDLE: Duration = Duration::from_secs(30);
const LONG_IDLE: Duration = Duration::from_secs(3600);
const MAX_LONG_CONNECTIONS: i64 = 500_000_000;

// The application still chooses a finite lifetime budget. Extended budgets
// require an explicit operator grant AND scoped graceful signal handling.
// Legacy budgets and their 30-second idle timeout are unchanged.
fn route_idle(
    max: i64,
    long_run: Option<&std::ffi::OsStr>,
    graceful: Option<&std::ffi::OsStr>,
) -> Option<Duration> {
    if (1..=10_000).contains(&max) {
        return Some(IDLE);
    }
    if (10_001..=MAX_LONG_CONNECTIONS).contains(&max)
        && long_run == Some(std::ffi::OsStr::new("1"))
        && graceful == Some(std::ffi::OsStr::new("1"))
    {
        Some(LONG_IDLE)
    } else {
        None
    }
}

#[derive(Default)]
pub struct JsonSink {
    bytes: Vec<u8>,
    failed: bool,
}
impl Write for JsonSink {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.failed
            || self
                .bytes
                .len()
                .checked_add(data.len())
                .is_none_or(|n| n > MAX_JSON)
        {
            self.failed = true;
            return Err(io::Error::other("JSON response exceeds payload budget"));
        }
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl JsonSink {
    fn value(&mut self, value: &impl Serialize) {
        if !self.failed && serde_json::to_writer(&mut *self, value).is_err() {
            self.failed = true;
        }
    }
    fn finish(self) -> Option<Vec<u8>> {
        if self.failed || strict_value(&self.bytes).is_none() {
            None
        } else {
            Some(self.bytes)
        }
    }
}
// Only generated adapters may call the following functions. The sink is a mutable
// stack-local in the runtime and all calls are synchronous, with no escaped pointer.
/// # Safety
/// sink is a valid exclusive JsonSink from the typed callback.
#[no_mangle]
pub unsafe extern "C" fn tern_json_token(sink: *mut JsonSink, token: i32) {
    let s = unsafe { &mut *sink };
    match token {
        0 => {
            let _ = s.write_all(b"null");
        }
        91 | 93 | 123 | 125 | 44 | 58 => {
            let _ = s.write_all(&[token as u8]);
        }
        _ => s.failed = true,
    }
}
/// # Safety
/// sink is a valid exclusive JsonSink from the typed callback.
#[no_mangle]
pub unsafe extern "C" fn tern_json_int(sink: *mut JsonSink, v: i64) {
    unsafe { &mut *sink }.value(&v)
}
/// # Safety
/// sink is a valid exclusive JsonSink from the typed callback.
#[no_mangle]
pub unsafe extern "C" fn tern_json_float(sink: *mut JsonSink, v: f64) {
    let s = unsafe { &mut *sink };
    if v.is_finite() {
        s.value(&v)
    } else {
        s.failed = true
    }
}
/// # Safety
/// sink is a valid exclusive JsonSink from the typed callback.
#[no_mangle]
pub unsafe extern "C" fn tern_json_bool(sink: *mut JsonSink, v: i32) {
    let s = unsafe { &mut *sink };
    match v {
        0 => s.value(&false),
        1 => s.value(&true),
        _ => s.failed = true,
    }
}
/// # Safety
/// sink is a valid exclusive JsonSink; ptr is a compiler static NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_json_string(sink: *mut JsonSink, ptr: *const c_char) {
    let s = unsafe { &mut *sink };
    if ptr.is_null() {
        s.failed = true;
        return;
    }
    match unsafe { CStr::from_ptr(ptr) }.to_str() {
        Ok(v) if v.len() <= MAX_JSON => s.value(&v),
        _ => s.failed = true,
    }
}
/// # Safety
/// Only called synchronously by the Text runtime, with a valid exclusive sink
/// and readable UTF-8 bytes for this call.
#[no_mangle]
pub unsafe extern "C" fn tern_json_utf8(sink: *mut JsonSink, ptr: *const u8, len: i64) {
    let s = unsafe { &mut *sink };
    let Ok(len) = usize::try_from(len) else {
        s.failed = true;
        return;
    };
    if ptr.is_null() || len > MAX_JSON {
        s.failed = true;
        return;
    }
    match std::str::from_utf8(unsafe { std::slice::from_raw_parts(ptr, len) }) {
        Ok(value) => s.value(&value),
        Err(_) => s.failed = true,
    }
}
#[derive(Debug)]
enum Wire {
    Int,
    Float,
    Bool,
    Record(Vec<(String, Wire)>),
    Array(Box<Wire>, usize),
    Option(Box<Wire>),
    Result(Box<Wire>, Box<Wire>),
}
impl Wire {
    fn words(&self) -> usize {
        match self {
            Self::Int | Self::Float | Self::Bool => 1,
            Self::Record(fields) => fields.iter().map(|(_, f)| f.words()).sum(),
            Self::Array(t, n) => t.words() * n,
            Self::Option(t) => 1 + t.words(),
            Self::Result(a, b) => 1 + a.words() + b.words(),
        }
    }
    fn nodes(&self) -> usize {
        match self {
            Self::Int | Self::Float | Self::Bool => 1,
            Self::Record(fields) => 1 + fields.iter().map(|(_, f)| f.nodes()).sum::<usize>(),
            Self::Array(t, n) => 1 + t.nodes() * (*n).max(1),
            Self::Option(t) => 1 + t.nodes(),
            Self::Result(a, b) => 1 + a.nodes() + b.nodes(),
        }
    }
    fn shape(v: &Value, depth: usize) -> Option<Self> {
        if depth > 12 {
            return None;
        }
        let w = if let Some(list) = v.get("anyOf") {
            let list = list.as_array()?;
            if list.len() != 2 || list[1]["type"] != "null" {
                return None;
            }
            Self::Option(Box::new(Self::shape(&list[0], depth + 1)?))
        } else if let Some(list) = v.get("oneOf") {
            let list = list.as_array()?;
            if list.len() != 2 {
                return None;
            }
            let tagged = |value: &Value, key: &str| -> Option<Wire> {
                if value["type"] != "object"
                    || value["additionalProperties"] != false
                    || value["required"] != serde_json::json!([key])
                    || value["properties"].as_object()?.len() != 1
                {
                    return None;
                }
                Self::shape(value["properties"].get(key)?, depth + 1)
            };
            Self::Result(
                Box::new(tagged(&list[0], "ok")?),
                Box::new(tagged(&list[1], "err")?),
            )
        } else {
            match v["type"].as_str()? {
                "integer" => Self::Int,
                "number" => Self::Float,
                "boolean" => Self::Bool,
                "array" => {
                    let n = usize::try_from(v["minItems"].as_u64()?).ok()?;
                    if n > 1024 || v["maxItems"].as_u64() != Some(n as u64) {
                        return None;
                    }
                    Self::Array(Box::new(Self::shape(&v["items"], depth + 1)?), n)
                }
                "object" => {
                    let props = v["properties"].as_object()?;
                    let required = v["required"].as_array()?;
                    if v["additionalProperties"] != false
                        || props.len() != required.len()
                        || props.len() > 128
                    {
                        return None;
                    }
                    let mut fields = Vec::new();
                    let mut seen = std::collections::BTreeSet::new();
                    for k in required {
                        let k = k.as_str()?;
                        if !seen.insert(k) {
                            return None;
                        }
                        fields.push((k.to_owned(), Self::shape(props.get(k)?, depth + 1)?))
                    }
                    Self::Record(fields)
                }
                _ => return None,
            }
        };
        // Every child has already been bounded; products/sums are small here.
        if w.words() > 8192 || w.nodes() > 8192 {
            return None;
        }
        Some(w)
    }
    fn pack(&self, v: &Value, out: &mut Vec<u64>) -> Option<()> {
        match self {
            Self::Int => out.push(v.as_i64()? as u64),
            Self::Float => out.push(v.as_f64().filter(|n| n.is_finite())?.to_bits()),
            Self::Bool => out.push(u64::from(v.as_bool()?)),
            Self::Record(fields) => {
                let obj = v.as_object()?;
                if obj.len() != fields.len() {
                    return None;
                }
                for (k, t) in fields {
                    t.pack(obj.get(k)?, out)?
                }
            }
            Self::Array(t, n) => {
                let items = v.as_array()?;
                if items.len() != *n {
                    return None;
                }
                for v in items {
                    t.pack(v, out)?
                }
            }
            Self::Option(t) => {
                if v.is_null() {
                    out.push(0);
                    out.resize(out.len() + t.words(), 0)
                } else {
                    out.push(1);
                    t.pack(v, out)?
                }
            }
            Self::Result(a, b) => {
                let obj = v.as_object()?;
                if obj.len() != 1 {
                    return None;
                }
                if let Some(v) = obj.get("ok") {
                    out.push(1);
                    a.pack(v, out)?;
                    out.resize(out.len() + b.words(), 0)
                } else {
                    out.push(0);
                    out.resize(out.len() + a.words(), 0);
                    b.pack(obj.get("err")?, out)?
                }
            }
        }
        Some(())
    }
}
type Schema = Wire;
fn parse_schema(s: &str) -> Option<Schema> {
    if s.len() > MAX_JSON {
        return None;
    }
    let v: Value = serde_json::from_str(s).ok()?;
    let w = Wire::shape(&v, 0)?;
    if !matches!(w, Wire::Record(_)) {
        return None;
    }
    Some(w)
}
fn parse_values(body: &[u8], schema: &Schema) -> Option<Vec<u64>> {
    let value = strict_value(body)?;
    let mut words = Vec::with_capacity(schema.words());
    schema.pack(&value, &mut words)?;
    (words.len() == schema.words()).then_some(words)
}
#[derive(Clone, Copy)]
enum Authentication<'a> {
    Open,
    Single(&'a Bearer),
    Users(&'a Users),
}
impl Authentication<'_> {
    fn protected(self) -> bool {
        !matches!(self, Self::Open)
    }
}
pub(super) struct Request {
    principal: Option<Principal>,
    pub(super) method: String,
    pub(super) target: String,
    pub(super) body: Vec<u8>,
}
fn remain(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
        .ok_or(io::Error::new(io::ErrorKind::TimedOut, "request deadline"))
}
fn read_chunk(stream: &mut Transport, buf: &mut [u8], deadline: Instant) -> Result<usize, u16> {
    remain(deadline).map_err(|_| 408u16)?;
    stream.deadline(deadline);
    match stream.read(buf) {
        Ok(0) => Err(400),
        Ok(n) => Ok(n),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
            ) =>
        {
            Err(408)
        }
        Err(_) => Err(400),
    }
}
fn read_request(
    stream: &mut Transport,
    deadline: Instant,
    post: bool,
    authentication: Authentication<'_>,
) -> Result<Request, u16> {
    let mut bytes = zeroize::Zeroizing::new(Vec::with_capacity(1024));
    let mut chunk = zeroize::Zeroizing::new([0u8; 1024]);
    let end = loop {
        if let Some(i) = bytes.windows(4).position(|x| x == b"\r\n\r\n") {
            break i + 4;
        }
        if bytes.len() >= MAX_HEADER {
            return Err(431);
        }
        let limit = (MAX_HEADER - bytes.len()).min(chunk.len());
        let n = read_chunk(stream, &mut chunk[..limit], deadline)?;
        bytes.extend_from_slice(&chunk[..n]);
    };
    if !bytes[..end]
        .iter()
        .all(|b| matches!(b, b'\r' | b'\n' | b'\t' | 32..=126))
    {
        return Err(400);
    }
    let head = std::str::from_utf8(&bytes[..end - 4]).map_err(|_| 400u16)?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next().ok_or(400u16)?.split(' ');
    let method = first.next().ok_or(400u16)?;
    let target = first.next().ok_or(400u16)?;
    let version = first.next().ok_or(400u16)?;
    if first.next().is_some()
        || version != "HTTP/1.1"
        || method.is_empty()
        || !method.bytes().all(|b| b.is_ascii_uppercase())
        || target.len() > 256
        || !target.starts_with('/')
        || !target.bytes().all(|b| b.is_ascii_graphic())
    {
        return Err(400);
    }
    let mut headers = BTreeMap::new();
    for line in lines {
        let (key, value) = line.split_once(':').ok_or(400u16)?;
        if key.is_empty()
            || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            || value.bytes().any(|b| b.is_ascii_control() && b != b'\t')
            || headers.len() >= 64
            || headers
                .insert(key.to_ascii_lowercase(), value.trim())
                .is_some()
        {
            return Err(400);
        }
    }
    if headers.get("host").is_none_or(|x| x.is_empty())
        || headers.contains_key("transfer-encoding")
        || headers.contains_key("expect")
        || headers.contains_key("upgrade")
    {
        return Err(400);
    }
    if !super::embedded::header_ok(
        headers.get("host").copied(),
        headers.get("origin").copied(),
        headers.get("sec-fetch-site").copied(),
        method,
    ) {
        return Err(403);
    }
    // Verify the operator bearer immediately after bounded header parsing,
    // before Content-Length body reads/JSON decoding/route dispatch.
    let principal = match authentication {
        Authentication::Open => None,
        Authentication::Single(bearer) => {
            if !bearer.matches(headers.get("authorization").copied()) {
                return Err(401);
            }
            None
        }
        Authentication::Users(users) => {
            let p = users
                .authenticate(headers.get("authorization").copied())
                .ok_or(401u16)?;
            if !users.may_access(p, method, target) {
                return Err(403);
            }
            Some(p)
        }
    };
    let size = if let Some(value) = headers.get("content-length") {
        if value.is_empty()
            || !value.bytes().all(|b| b.is_ascii_digit())
            || (value.len() > 1 && value.starts_with('0'))
        {
            return Err(400);
        }
        value.parse::<usize>().map_err(|_| 413u16)?
    } else if method == "POST" && post {
        return Err(411);
    } else {
        0
    };
    if size > MAX_BODY {
        return Err(413);
    }
    if method == "POST" && post {
        if headers.get("content-type").is_none_or(|v| {
            !v.eq_ignore_ascii_case("application/json")
                && !v.eq_ignore_ascii_case("application/json; charset=utf-8")
        }) {
            return Err(415);
        }
    } else if size != 0 && method != "POST" {
        return Err(400);
    }
    let method = method.to_owned();
    let target = target.to_owned();
    // Single request per TCP connection. Reject already buffered surplus; close after response.
    let mut body = bytes.split_off(end);
    if body.len() > size {
        return Err(400);
    }
    while body.len() < size {
        let limit = (size - body.len()).min(chunk.len());
        let n = read_chunk(stream, &mut chunk[..limit], deadline)?;
        body.extend_from_slice(&chunk[..n]);
    }
    Ok(Request {
        principal,
        method,
        target,
        body,
    })
}
fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        206 => "Partial Content",
        401 => "Unauthorized",
        403 => "Forbidden",
        409 => "Conflict",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        411 => "Length Required",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        _ => "Error",
    }
}
#[derive(Clone, Copy)]
enum Media {
    Plain,
    Json,
    Html,
    HydratedHtml,
    Embedded(super::embedded::Kind),
}
impl From<bool> for Media {
    fn from(json: bool) -> Self {
        if json {
            Self::Json
        } else {
            Self::Plain
        }
    }
}
fn write_response(
    stream: &mut Transport,
    status: u16,
    body: &[u8],
    media: Media,
    allowed_methods: &'static str,
    protected: bool,
) -> io::Result<()> {
    let allow = if status == 405 {
        format!("Allow: {allowed_methods}\r\n")
    } else {
        String::new()
    };
    let challenge = if protected && status == 401 {
        "WWW-Authenticate: Bearer\r\n"
    } else {
        ""
    };
    let retry = if status == 429 {
        "Retry-After: 1\r\n"
    } else {
        ""
    };
    let content = match media {
        Media::Plain => "text/plain; charset=utf-8",
        Media::Json => "application/json",
        Media::Html | Media::HydratedHtml => "text/html; charset=utf-8",
        Media::Embedded(kind) => kind.mime(),
    };
    let page_headers = if matches!(media, Media::Embedded(_)) {
        format!("Content-Security-Policy: {}\r\nCross-Origin-Resource-Policy: same-origin\r\nReferrer-Policy: no-referrer\r\n",super::embedded::CSP)
    } else if matches!(media, Media::Html | Media::HydratedHtml) {
        format!(
            "Content-Security-Policy: {}\r\nReferrer-Policy: no-referrer\r\n",
            if matches!(media, Media::HydratedHtml) {
                tern_json_core::page::HYDRATE_CSP
            } else {
                tern_json_core::page::SSR_CSP
            }
        )
    } else {
        String::new()
    };
    let head=format!("HTTP/1.1 {status} {}\r\nContent-Length: {}\r\nContent-Type: {content}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\n{allow}{challenge}{retry}{page_headers}\r\n",reason(status),body.len());
    let deadline = Instant::now() + REQUEST_DEADLINE;
    for mut data in [head.as_bytes(), body] {
        while !data.is_empty() {
            remain(deadline)?;
            stream.deadline(deadline);
            let n = stream.write(data)?;
            if n == 0 {
                return Err(io::ErrorKind::WriteZero.into());
            }
            data = &data[n..];
        }
    }
    stream.finish()
}
type Handler = extern "C" fn(*mut JsonSink, i64, *const u64);
fn handle(
    req: Request,
    prefix: &str,
    schema: Option<&Schema>,
    handler: Handler,
) -> Result<(Vec<u8>, bool), u16> {
    if req.method == "GET" && req.target == "/health" {
        return Ok((b"OK".to_vec(), false));
    }
    if req.method != if schema.is_some() { "POST" } else { "GET" } {
        return Err(405);
    }
    let id = super::parse_id(&req.target, prefix)?;
    let body = if let Some(schema) = schema {
        parse_values(&req.body, schema).ok_or(400u16)?
    } else {
        Vec::new()
    };
    let mut sink = JsonSink::default();
    let ptr = if schema.is_some() {
        body.as_ptr()
    } else {
        std::ptr::null()
    };
    // Values are copied scalars. Only compiler adapter sees this pointer.
    handler(&mut sink, id, ptr);
    sink.finish().map(|b| (b, true)).ok_or(500)
}
fn prefix_valid(s: &str) -> bool {
    s.len() <= 128
        && s.starts_with('/')
        && !s.ends_with('/')
        && s != "/health"
        && s.split('/').skip(1).all(|p| {
            !p.is_empty()
                && p != "."
                && p != ".."
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~'))
        })
}
fn serve(port: i64, prefix: &str, schema: Option<&Schema>, handler: Handler, max: i64) -> i64 {
    if !(1024..=65535).contains(&port) || !(1..=10000).contains(&max) || !prefix_valid(prefix) {
        return 64;
    }
    let addr = format!("127.0.0.1:{port}");
    if std::env::var("TERN_ALLOW_LISTEN").as_deref() != Ok(addr.as_str()) {
        return super::tern_http_denied(port);
    }
    serve_loop(&addr, max, schema.is_some(), |req| {
        match handle(req, prefix, schema, handler) {
            Ok((body, json)) => (200, body, json),
            Err(s) => (s, reason(s).as_bytes().to_vec(), false),
        }
    })
}
/// All native HTTP entry points share this bounded synchronous transport.
pub(super) fn serve_loop(
    addr: &str,
    max: i64,
    post: bool,
    handler: impl Fn(Request) -> (u16, Vec<u8>, bool),
) -> i64 {
    let allow = if post { "POST" } else { "GET" };
    serve_loop_response(addr, max, Some(IDLE), post, Authentication::Open, None, |req| {
        let (status, body, json) = handler(req);
        (status, Cow::Owned(body), json.into(), allow)
    })
}
type RouteReply = (u16, Cow<'static, [u8]>, Media, &'static str);

// A transport worker never executes generated callbacks. The only path to an
// application callback is the serial dispatcher on the original serving thread.
#[derive(Clone, Copy)]
struct ConnectionPolicy<'a> {
    require_post_json: bool,
    authentication: Authentication<'a>,
    tls: Option<&'a Arc<rustls::ServerConfig>>,
    access_log: bool,
}
impl ConnectionPolicy<'_> {
    fn serve(
        self,
        sequence: i64,
        socket: TcpStream,
        dispatch: impl FnOnce(Request) -> Option<RouteReply>,
    ) {
        let started = Instant::now();
        let mut status = 0;
        let mut bytes = 0;
        let mut written = false;
        if socket.set_nonblocking(false).is_ok() {
            if let Ok(mut stream) = Transport::connect(socket, self.tls) {
                let reply: Option<RouteReply> = match read_request(
                    &mut stream,
                    Instant::now() + REQUEST_DEADLINE,
                    self.require_post_json,
                    self.authentication,
                ) {
                    Ok(r) => dispatch(r),
                    // Framing/auth errors may leave unread attacker data in TCP.
                    // Send a single header with Content-Length: 0. A separate
                    // error-body record could be lost when closing that socket.
                    Err(s) => Some((s, Cow::Borrowed(&[]), Media::Plain, "GET, POST")),
                };
                if let Some((code, body, media, allow)) = reply {
                    status = code;
                    bytes = body.len();
                    written = write_response(
                        &mut stream,
                        code,
                        &body,
                        media,
                        allow,
                        self.authentication.protected(),
                    )
                    .is_ok();
                }
            }
        }
        if self.access_log {
            eprintln!("{{\"event\":\"http.access\",\"sequence\":{sequence},\"status\":{status},\"response_bytes\":{bytes},\"duration_ms\":{},\"protected\":{},\"written\":{written}}}",started.elapsed().as_millis(),self.authentication.protected());
        }
    }
}
fn worker_count(value: Option<&std::ffi::OsStr>) -> Option<usize> {
    match value {
        None => Some(1),
        Some(value) => match value.to_str()?.as_bytes() {
            [n @ b'1'..=b'8'] => Some(usize::from(n - b'0')),
            _ => None,
        },
    }
}
enum WorkerEvent {
    Dispatch(Request, mpsc::Sender<RouteReply>),
    Done(usize, bool),
}
fn parallel_connections(
    listener: TcpListener,
    max: i64,
    idle: Option<Duration>,
    workers: usize,
    policy: ConnectionPolicy<'_>,
    graceful: Option<&Graceful>,
    handler: impl Fn(Request) -> RouteReply,
) -> i64 {
    #[cfg(unix)]
    let wake = super::wake::enabled()
        .then(super::wake::Wake::new)
        .and_then(Result::ok);
    std::thread::scope(|scope| {
        // Each slot has at most one owned socket, no unbounded connection queue.
        let (events, rx) = mpsc::sync_channel(workers * 2);
        let mut slots = Vec::with_capacity(workers);
        for slot in 0..workers {
            let (jobs, job_rx) = mpsc::sync_channel::<(i64, TcpStream)>(1);
            let events = events.clone();
            #[cfg(unix)]
            let wake = wake.as_ref();
            scope.spawn(move || {
                while let Ok((sequence, socket)) = job_rx.recv() {
                    let completed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        policy.serve(sequence, socket, |request| {
                            let (reply, response) = mpsc::channel();
                            events.send(WorkerEvent::Dispatch(request, reply)).ok()?;
                            #[cfg(unix)]
                            if let Some(wake) = wake {
                                wake.signal();
                            }
                            response.recv().ok()
                        });
                    }))
                    .is_ok();
                    // A failed worker stops further accepts but lets other slots drain.
                    let sent = events.send(WorkerEvent::Done(slot, completed)).is_ok();
                    #[cfg(unix)]
                    if let Some(wake) = wake {
                        wake.signal();
                    }
                    if !sent || !completed {
                        break;
                    }
                }
            });
            slots.push((jobs, false));
        }
        drop(events);
        let mut listener = Some(listener);
        let mut accepted = 0;
        let mut active = 0;
        let mut idle_until = idle.map(|duration| Instant::now() + duration);
        let mut result = 0;
        let mut pending_event = None;
        loop {
            // Always service pending dispatches before accepting another socket.
            loop {
                // Stop listening before running pending callbacks once a
                // request is observed; their accepted sockets still drain.
                if shutdown::requested(graceful) && listener.take().is_some() {
                    eprintln!("TernWeb graceful shutdown: stopped accepting; draining accepted connections");
                }
                // A blocking channel receive below can wake immediately on
                // worker work. Handle that oldest event before draining newer
                // ones (without an extra queue or moving app callbacks).
                match pending_event
                    .take()
                    .map(Ok)
                    .unwrap_or_else(|| rx.try_recv())
                {
                    Ok(WorkerEvent::Dispatch(request, reply)) => {
                        // The handler is deliberately not required to be Send.
                        let _ = reply.send(handler(request));
                    }
                    Ok(WorkerEvent::Done(slot, completed)) => {
                        if !completed {
                            result = 70;
                        }
                        slots[slot].1 = false;
                        active -= 1;
                        if active == 0 {
                            idle_until = idle.map(|duration| Instant::now() + duration);
                        }
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => return 69,
                }
            }
            if shutdown::requested(graceful) && listener.take().is_some() {
                eprintln!(
                    "TernWeb graceful shutdown: stopped accepting; draining accepted connections"
                );
            }
            if active == 0
                && (listener.is_none()
                    || accepted == max
                    || result != 0
                    || idle_until.is_some_and(|deadline| Instant::now() >= deadline))
            {
                break;
            }
            if let Some(listener) = listener
                .as_ref()
                .filter(|_| result == 0 && accepted < max && active < workers)
            {
                match listener.accept() {
                    Ok((socket, _)) => {
                        accepted += 1;
                        let Some(slot) = slots.iter_mut().find(|slot| !slot.1) else {
                            return 69;
                        };
                        if slot.0.send((accepted, socket)).is_err() {
                            result = 69;
                        } else {
                            slot.1 = true;
                            active += 1;
                        }
                        continue;
                    }
                    Err(e)
                        if e.kind() == io::ErrorKind::WouldBlock
                            || e.kind() == io::ErrorKind::Interrupted => {}
                    Err(_) => result = 69,
                }
            }
            #[cfg(unix)]
            if let Some(wake) = wake.as_ref() {
                let accept = listener
                    .as_ref()
                    .filter(|_| result == 0 && accepted < max && active < workers);
                if wake.wait(accept) {
                    continue;
                }
            }
            // Only the idle listener needs a timer poll. While a worker owns
            // a connection, block on its bounded event channel instead of
            // imposing a fixed sleep on Dispatch/Done. The timeout still
            // allows new accepts whenever an empty slot exists.
            if active == 0 {
                std::thread::sleep(Duration::from_millis(2));
            } else {
                match rx.recv_timeout(Duration::from_millis(2)) {
                    Ok(event) => pending_event = Some(event),
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => return 69,
                }
            }
        }
        // Closing channels releases idle workers; scope joins every worker.
        drop(slots);
        result
    })
}
fn serve_loop_response(
    addr: &str,
    max: i64,
    idle: Option<Duration>,
    require_post_json: bool,
    authentication: Authentication<'_>,
    tls: Option<&Arc<rustls::ServerConfig>>,
    handler: impl Fn(Request) -> RouteReply,
) -> i64 {
    let Some(workers) = worker_count(std::env::var_os("TERN_HTTP_WORKERS").as_deref()) else {
        eprintln!("TERN-R0104: invalid HTTP worker count (expected 1..8)");
        return 64;
    };
    let (rate, fuel) = match configuration() {
        Ok(config) => config,
        Err(setting) => {
            eprintln!("TERN-R0106: invalid HTTP limit: {setting}");
            return 64;
        }
    };
    let rate = RefCell::new(rate);
    let user_rates = RefCell::new(match authentication {
        Authentication::Users(users) => match user_configuration(users.len()) {
            Ok(r) => r,
            Err(setting) => {
                eprintln!("TERN-R0106: invalid HTTP user limit: {setting}");
                return 64;
            }
        },
        _ => Vec::new(),
    });
    let admitted = |req: Request| -> RouteReply {
        if let Some(p) = req.principal {
            if !user_rates
                .borrow_mut()
                .get_mut(p.slot)
                .is_some_and(|r| r.allow(Instant::now()))
            {
                return (429, Cow::Borrowed(&[]), Media::Plain, "");
            }
        }
        if rate
            .borrow_mut()
            .as_mut()
            .is_some_and(|r| !r.allow(Instant::now()))
        {
            return (429, Cow::Borrowed(&[]), Media::Plain, "");
        }
        let _guard = FuelScope::enter(fuel);
        handler(req)
    };
    let graceful = match Graceful::configure() {
        Ok(value) => value,
        Err(status) => return status,
    };
    let Ok(listener) = TcpListener::bind(addr) else {
        eprintln!("TERN-R0103: cannot bind {addr}");
        return 69;
    };
    if listener.set_nonblocking(true).is_err() {
        return 69;
    }
    if idle.is_none() {
        eprintln!("TernWeb typed JSON listening on {addr}; persistent local dev session; workers {workers}");
    } else {
        eprintln!("TernWeb typed JSON listening on {addr}; max {max} connections; workers {workers}");
    }
    let policy = ConnectionPolicy {
        require_post_json,
        authentication,
        tls,
        access_log: std::env::var("TERN_HTTP_ACCESS_LOG").as_deref() == Ok("1"),
    };
    let result = if workers > 1 {
        parallel_connections(
            listener,
            max,
            idle,
            workers,
            policy,
            graceful.as_ref(),
            admitted,
        )
    } else {
        serial_connections(listener, max, idle, policy, graceful.as_ref(), admitted)
    };
    if shutdown::requested(graceful.as_ref()) {
        eprintln!("TernWeb graceful shutdown: accepted connections drained; status {result}");
    }
    result
}

fn serial_connections(
    listener: TcpListener,
    max: i64,
    idle: Option<Duration>,
    policy: ConnectionPolicy<'_>,
    graceful: Option<&Graceful>,
    handler: impl Fn(Request) -> RouteReply,
) -> i64 {
    for sequence in 1..=max {
        let wait = idle.map(|duration| Instant::now() + duration);
        let socket = loop {
            if shutdown::requested(graceful) {
                eprintln!(
                    "TernWeb graceful shutdown: stopped accepting; draining accepted connections"
                );
                return 0;
            }
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    if wait.is_some_and(|deadline| Instant::now() >= deadline) {
                        return 0;
                    }
                    #[cfg(unix)]
                    if super::wake::enabled() && super::wake::wait_listener(&listener) {
                        continue;
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => return 69,
            }
        };
        // Existing accepted connection finishes within existing IO phase
        // deadlines; the application callback itself is not preempted.
        policy.serve(sequence, socket, |req| Some(handler(req)));
    }
    0
}

/// # Safety
/// prefix and optional schema are compiler-generated static UTF-8 strings.
/// handler is the matching generated synchronous adapter for this schema.
#[no_mangle]
pub unsafe extern "C" fn tern_http_typed(
    port: i64,
    prefix: *const c_char,
    handler: Handler,
    schema: *const c_char,
    max: i64,
) -> i64 {
    if prefix.is_null() {
        return 64;
    }
    std::panic::catch_unwind(|| {
        let Ok(prefix) = unsafe { CStr::from_ptr(prefix) }.to_str() else {
            return 64;
        };
        let schema = if schema.is_null() {
            None
        } else {
            let Ok(s) = unsafe { CStr::from_ptr(schema) }.to_str() else {
                return 64;
            };
            let Some(s) = parse_schema(s) else { return 64 };
            Some(s)
        };
        serve(port, prefix, schema.as_ref(), handler, max)
    })
    .unwrap_or(70)
}
// Distinct owned Text endpoint. Strict JSON is parsed before a unique copy
// is created by the compiler adapter. Never reinterpret network data as String.
type TextHandler = extern "C" fn(*mut JsonSink, i64, *const u8, i64);
fn parse_text(bytes: &[u8]) -> Option<String> {
    let Value::Object(mut object) = strict_value(bytes)? else {
        return None;
    };
    if object.len() != 1 {
        return None;
    }
    let Value::String(text) = object.remove("text")? else {
        return None;
    };
    if text.contains('\0') {
        return None;
    }
    Some(text)
}
fn handle_text(
    req: Request,
    prefix: &str,
    post: bool,
    handler: TextHandler,
) -> Result<(Vec<u8>, bool), u16> {
    if req.method == "GET" && req.target == "/health" {
        return Ok((b"OK".to_vec(), false));
    }
    if req.method != if post { "POST" } else { "GET" } {
        return Err(405);
    }
    let id = super::parse_id(&req.target, prefix)?;
    let body = if post {
        parse_text(&req.body).ok_or(400u16)?
    } else {
        String::new()
    };
    let mut sink = JsonSink::default();
    handler(&mut sink, id, body.as_ptr(), body.len() as i64);
    sink.finish().map(|bytes| (bytes, true)).ok_or(500)
}
/// # Safety
/// Prefix is a valid compiler static UTF-8 string; callback must be the matching
/// generated Text adapter. It sees the byte span only for the synchronous call.
#[no_mangle]
pub unsafe extern "C" fn tern_http_typed_text(
    port: i64,
    prefix: *const c_char,
    handler: TextHandler,
    method: i32,
    max: i64,
) -> i64 {
    if prefix.is_null()
        || !matches!(method, 0 | 1)
        || !(1024..=65535).contains(&port)
        || !(1..=10000).contains(&max)
    {
        return 64;
    }
    let Ok(prefix) = unsafe { CStr::from_ptr(prefix) }.to_str() else {
        return 64;
    };
    if !prefix_valid(prefix) {
        return 64;
    }
    let addr = format!("127.0.0.1:{port}");
    if std::env::var("TERN_ALLOW_LISTEN").as_deref() != Ok(addr.as_str()) {
        return super::tern_http_denied(port);
    }
    let post = method == 1;
    std::panic::catch_unwind(|| {
        serve_loop(&addr, max, post, |req| {
            match handle_text(req, prefix, post, handler) {
                Ok((body, json)) => (200, body, json),
                Err(status) => (status, reason(status).as_bytes().to_vec(), false),
            }
        })
    })
    .unwrap_or(70)
}
/// Compiler ABI: pointers reference static strings and correctly typed adapters,
/// no application-supplied raw addresses or dynamic registration. Mode:
/// 0 numeric GET, 1 numeric POST, 2 owned Text GET, 3 owned Text POST, 4 escaped HTML page GET, 5 opt-in hydrated page GET.
#[repr(C)]
pub struct RouteEntry {
    prefix: *const c_char,
    mode: i32,
    schema: *const c_char,
    numeric: Option<Handler>,
    text: Option<TextHandler>,
}
enum Action {
    Numeric(Handler, Option<Schema>),
    Text(TextHandler),
    Page(TextHandler),
    Hydrate(TextHandler),
}
struct Route {
    prefix: String,
    post: bool,
    action: Action,
}
unsafe fn read_table(entries: &[RouteEntry]) -> Option<Vec<Route>> {
    let mut routes = Vec::with_capacity(entries.len());
    let mut seen = std::collections::BTreeSet::new();
    for entry in entries {
        if entry.prefix.is_null() || !matches!(entry.mode, 0..=5) {
            return None;
        }
        let prefix = unsafe { CStr::from_ptr(entry.prefix) }
            .to_str()
            .ok()?
            .to_owned();
        let post = matches!(entry.mode, 1 | 3);
        if !prefix_valid(&prefix) || !seen.insert((post, prefix.clone())) {
            return None;
        }
        let action = if entry.mode >= 2 {
            if entry.numeric.is_some() || !entry.schema.is_null() {
                return None;
            }
            if entry.mode == 5 {
                Action::Hydrate(entry.text?)
            } else if entry.mode == 4 {
                Action::Page(entry.text?)
            } else {
                Action::Text(entry.text?)
            }
        } else {
            if entry.text.is_some() || post == entry.schema.is_null() {
                return None;
            }
            let schema = if post {
                Some(parse_schema(
                    unsafe { CStr::from_ptr(entry.schema) }.to_str().ok()?,
                )?)
            } else {
                None
            };
            Action::Numeric(entry.numeric?, schema)
        };
        routes.push(Route {
            prefix,
            post,
            action,
        });
    }
    Some(routes)
}
fn route_error(status: u16, allow: &'static str) -> RouteReply {
    (
        status,
        Cow::Borrowed(reason(status).as_bytes()),
        Media::Plain,
        allow,
    )
}
thread_local! {
    static PRINCIPAL: Cell<Option<i64>> = const { Cell::new(None) };
}
struct PrincipalScope(Option<i64>);
impl PrincipalScope {
    fn enter(p: Option<Principal>) -> Self {
        Self(PRINCIPAL.with(|v| v.replace(p.map(|p| p.id))))
    }
}
impl Drop for PrincipalScope {
    fn drop(&mut self) {
        PRINCIPAL.with(|v| v.set(self.0));
    }
}
/// Compiler-only adapter helper; fail closed outside a scoped authorized callback.
#[no_mangle]
pub extern "C" fn tern_http_principal() -> i64 {
    PRINCIPAL.with(Cell::get).unwrap_or_else(|| {
        eprintln!("TERN-R0108: authenticated principal unavailable");
        std::process::exit(77)
    })
}
fn embedded_reply(body: &'static [u8], kind: super::embedded::Kind) -> RouteReply {
    (200, Cow::Borrowed(body), Media::Embedded(kind), "GET")
}
fn dispatch_routes(req: Request, routes: &[Route]) -> RouteReply {
    if let Some((body, kind)) = super::embedded::lookup(&req.target) {
        return if req.method == "GET" {
            embedded_reply(body, kind)
        } else {
            route_error(405, "GET")
        };
    }
    if req.target == "/health" {
        return if req.method == "GET" {
            (200, Cow::Borrowed(b"OK"), Media::Plain, "GET")
        } else {
            route_error(405, "GET")
        };
    }
    // Last slash separates prefix from the canonical numeric id.
    // Exact prefix matching means /a is never the handler for /a/b/1.
    let Some((prefix, _)) = req.target.rsplit_once('/') else {
        return route_error(404, "GET, POST");
    };
    let mut get = None;
    let mut post = None;
    for (index, route) in routes
        .iter()
        .enumerate()
        .filter(|(_, route)| route.prefix == prefix)
    {
        if route.post {
            post = Some((index, route));
        } else {
            get = Some((index, route));
        }
    }
    let allow = match (get.is_some(), post.is_some()) {
        (true, true) => "GET, POST",
        (true, false) => "GET",
        (false, true) => "POST",
        (false, false) => return route_error(404, "GET, POST"),
    };
    if let Err(status) = super::parse_id(&req.target, prefix) {
        return route_error(status, allow);
    }
    let route = match req.method.as_str() {
        "GET" => get,
        "POST" => post,
        _ => None,
    };
    let Some((index, route)) = route else {
        return route_error(405, allow);
    };
    if req.principal.is_some_and(|p| p.mask & (1u16 << index) == 0) {
        return route_error(403, allow);
    }
    let _principal = PrincipalScope::enter(req.principal);
    let result = match &route.action {
        Action::Numeric(handler, schema) => handle(req, &route.prefix, schema.as_ref(), *handler),
        Action::Text(handler) => handle_text(req, &route.prefix, route.post, *handler),
        Action::Page(handler) | Action::Hydrate(handler) => {
            let hydrated = matches!(&route.action, Action::Hydrate(_));
            // The existing Text adapter returns one bounded, encoded string,
            // releasing the owned Text before returning. Decode that string
            // and strictly validate/render its page-data JSON on this same
            // serial application thread. No author HTML or raw response path.
            return match handle_text(req, &route.prefix, false, *handler) {
                Ok((body, true)) => {
                    match serde_json::from_slice::<String>(&body)
                        .ok()
                        .and_then(|data| {
                            if hydrated {
                                tern_json_core::page::render_hydrated(data.as_bytes()).ok()
                            } else {
                                tern_json_core::page::render_dynamic(data.as_bytes()).ok()
                            }
                        }) {
                        Some(page) => (
                            200,
                            Cow::Owned(page),
                            if hydrated {
                                Media::HydratedHtml
                            } else {
                                Media::Html
                            },
                            allow,
                        ),
                        None => route_error(500, allow),
                    }
                }
                Ok(_) => route_error(500, allow),
                Err(status) => route_error(status, allow),
            };
        }
    };
    match result {
        Ok((body, json)) => (200, Cow::Owned(body), json.into(), allow),
        Err(status) => route_error(status, allow),
    }
}
/// # Safety
/// table is a valid aligned compiler-generated static array of count RouteEntry
/// values; contained prefix/schema pointers and callback signatures are valid as
/// described by RouteEntry. No pointer can be retained by user TernScript code.
#[no_mangle]
pub unsafe extern "C" fn tern_http_routes(
    port: i64,
    table: *const RouteEntry,
    count: i64,
    max: i64,
) -> i64 {
    unsafe { serve_route_table(port, table, count, max, false, false, false) }
}
/// # Safety
/// Same compiler-generated static RouteEntry table ABI as tern_http_routes.
/// Requires an independent private operator bearer file; no fallback.
#[no_mangle]
pub unsafe extern "C" fn tern_http_routes_auth(
    port: i64,
    table: *const RouteEntry,
    count: i64,
    max: i64,
) -> i64 {
    unsafe { serve_route_table(port, table, count, max, true, false, false) }
}
/// # Safety
/// Compiler-generated static table, as for tern_http_routes. TLS credentials
/// supplied by operator and validated before listener bind. No plaintext fallback.
#[no_mangle]
pub unsafe extern "C" fn tern_http_routes_tls(
    port: i64,
    table: *const RouteEntry,
    count: i64,
    max: i64,
) -> i64 {
    unsafe { serve_route_table(port, table, count, max, false, true, false) }
}
/// # Safety
/// Same compiler table; both TLS and operator bearer are mandatory.
#[no_mangle]
pub unsafe extern "C" fn tern_http_routes_tls_auth(
    port: i64,
    table: *const RouteEntry,
    count: i64,
    max: i64,
) -> i64 {
    unsafe { serve_route_table(port, table, count, max, true, true, false) }
}
/// # Safety
/// Valid static RouteEntry table; user credentials, exact scopes, TLS and
/// separate operator grant required. No fallback to legacy single bearer.
#[no_mangle]
pub unsafe extern "C" fn tern_http_routes_tls_users(
    port: i64,
    table: *const RouteEntry,
    count: i64,
    max: i64,
) -> i64 {
    unsafe { serve_route_table(port, table, count, max, true, true, true) }
}
unsafe fn serve_route_table(
    port: i64,
    table: *const RouteEntry,
    count: i64,
    max: i64,
    authenticated: bool,
    encrypted: bool,
    scoped: bool,
) -> i64 {
    if table.is_null() || !(1..=16).contains(&count) || !(1024..=65535).contains(&port) {
        return 64;
    }
    let Some(idle) = route_idle(
        max,
        std::env::var_os("TERN_HTTP_LONG_RUN").as_deref(),
        std::env::var_os("TERN_HTTP_GRACEFUL").as_deref(),
    ) else {
        eprintln!("TERN-R0101: extended connection budget requires TERN_HTTP_LONG_RUN=1 and TERN_HTTP_GRACEFUL=1 (10001..500000000)");
        return 64;
    };
    let addr = format!("127.0.0.1:{port}");
    if std::env::var("TERN_ALLOW_LISTEN").as_deref() != Ok(addr.as_str()) {
        return super::tern_http_denied(port);
    }
    let bearer = if authenticated && !scoped {
        match Bearer::load_env() {
            Ok(secret) => Some(secret),
            Err(_) => {
                eprintln!("TERN-R0105: operator bearer file missing or invalid");
                return 77;
            }
        }
    } else {
        None
    };
    std::panic::catch_unwind(|| {
        let tls = if encrypted {
            match tls_config() {
                Ok(config) => Some(config),
                Err(_) => {
                    eprintln!("TERN-R0106: operator TLS certificate or key missing or invalid");
                    return 77;
                }
            }
        } else {
            None
        };
        let entries = unsafe { std::slice::from_raw_parts(table, count as usize) };
        let Some(routes) = (unsafe { read_table(entries) }) else {
            return 64;
        };
        if routes
            .iter()
            .any(|r| matches!(r.action, Action::Hydrate(_)))
            && (authenticated
                || encrypted
                || std::env::var("TERN_ALLOW_HYDRATE").as_deref() != Ok("loopback"))
        {
            eprintln!("TERN-R0107: explicit plaintext loopback hydration permission required");
            return 77;
        }
        let users = if scoped {
            if std::env::var("TERN_ALLOW_USERS").as_deref() != Ok("loopback") {
                eprintln!("TERN-R0108: explicit loopback user authorization required");
                return 77;
            }
            let scopes = routes
                .iter()
                .map(|r| format!("{}:{}", if r.post { "POST" } else { "GET" }, r.prefix))
                .collect();
            match Users::load_env(scopes) {
                Ok(users) => Some(users),
                Err(_) => {
                    eprintln!("TERN-R0108: operator users file missing or invalid");
                    return 77;
                }
            }
        } else {
            None
        };
        if !super::embedded::activate(port,authenticated||encrypted||scoped||routes.iter().any(|r|matches!(r.action,Action::Hydrate(_)|Action::Page(_)))) {
            eprintln!("TERN-R0109: embedded UI requires explicit plaintext loopback typed JSON authorization");return 77;
        }
        let authentication = match (bearer.as_ref(), users.as_ref()) {
            (Some(b), None) => Authentication::Single(b),
            (None, Some(u)) => Authentication::Users(u),
            (None, None) if !authenticated => Authentication::Open,
            _ => return 77,
        };
        // Only the explicitly scoped local development invocation can bypass
        // the lifetime budget. Authentication, request deadlines, workers,
        // fuel and other admission limits remain unchanged.
        let persistent_dev = !authenticated && !encrypted && !scoped
            && std::env::var("TERN_HTTP_DEV_SESSION").as_deref() == Ok(addr.as_str());
        let (max, idle) = if persistent_dev {
            (i64::MAX, None)
        } else {
            (max, Some(idle))
        };
        serve_loop_response(&addr, max, idle, true, authentication, tls.as_ref(), |req| {
            dispatch_routes(req, &routes)
        })
    })
    .unwrap_or(70)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extended_budget_requires_exact_operator_grants() {
        use std::ffi::OsStr;
        let yes = Some(OsStr::new("1"));
        for max in [1, 10_000] {
            assert_eq!(route_idle(max, None, None), Some(IDLE));
            assert_eq!(route_idle(max, yes, yes), Some(IDLE));
        }
        for max in [10_001, MAX_LONG_CONNECTIONS] {
            assert_eq!(route_idle(max, yes, yes), Some(LONG_IDLE));
            assert_eq!(route_idle(max, yes, None), None);
            assert_eq!(route_idle(max, None, yes), None);
            assert_eq!(route_idle(max, Some(OsStr::new("01")), yes), None);
        }
        for max in [i64::MIN, 0, MAX_LONG_CONNECTIONS + 1, i64::MAX] {
            assert_eq!(route_idle(max, yes, yes), None);
        }
    }
    extern "C" fn numeric_stub(_: *mut JsonSink, _: i64, _: *const u64) {}
    extern "C" fn text_stub(_: *mut JsonSink, _: i64, _: *const u8, _: i64) {}
    #[test]
    fn embedded_reply_borrows_immutable_asset_without_copy() {
        static BYTES: &[u8] = b"immutable compile-time asset";
        let (_, body, _, _) = embedded_reply(BYTES, super::super::embedded::Kind::Script);
        match body {
            Cow::Borrowed(bytes) => assert!(std::ptr::eq(bytes, BYTES)),
            Cow::Owned(_) => panic!("embedded asset was copied"),
        }
        let (_, reason, _, _) = route_error(404, "GET");
        assert!(matches!(reason, Cow::Borrowed(_)));
    }
    #[test]
    fn principal_scope_does_not_leak() {
        assert_eq!(PRINCIPAL.with(Cell::get), None);
        let p = Principal {
            id: i64::MAX,
            slot: 0,
            mask: 1,
        };
        {
            let _scope = PrincipalScope::enter(Some(p));
            assert_eq!(tern_http_principal(), i64::MAX);
            {
                let _nested = PrincipalScope::enter(None);
                assert_eq!(PRINCIPAL.with(Cell::get), None);
            }
            assert_eq!(tern_http_principal(), i64::MAX);
        }
        assert_eq!(PRINCIPAL.with(Cell::get), None);
    }
    #[test]
    fn multi_route_table_validation() {
        let numeric = || RouteEntry {
            prefix: c"/items".as_ptr(),
            mode: 0,
            schema: std::ptr::null(),
            numeric: Some(numeric_stub),
            text: None,
        };
        let text = || RouteEntry {
            prefix: c"/items".as_ptr(),
            mode: 3,
            schema: std::ptr::null(),
            numeric: None,
            text: Some(text_stub),
        };
        assert_eq!(
            unsafe { read_table(&[numeric(), text()]) }.unwrap().len(),
            2
        );
        assert!(unsafe { read_table(&[numeric(), numeric()]) }.is_none());
        let mut page = text();
        page.mode = 4;
        page.prefix = c"/page".as_ptr();
        assert_eq!(unsafe { read_table(&[numeric(), page]) }.unwrap().len(), 2);
        let mut page = text();
        page.mode = 4;
        assert!(unsafe { read_table(&[numeric(), page]) }.is_none());
        let mut page = text();
        page.mode = 4;
        page.schema = c"{}".as_ptr();
        assert!(unsafe { read_table(&[page]) }.is_none());
        let mut page = text();
        page.mode = 4;
        page.text = None;
        assert!(unsafe { read_table(&[page]) }.is_none());
        let mut page = text();
        page.mode = 5;
        page.prefix = c"/hydrate".as_ptr();
        let routes = unsafe { read_table(&[page]) }.unwrap();
        assert!(!routes[0].post && matches!(routes[0].action, Action::Hydrate(_)));
        let mut invalid = text();
        invalid.mode = 6;
        assert!(unsafe { read_table(&[invalid]) }.is_none());
        let mut invalid = text();
        invalid.mode = 5;
        invalid.schema = c"{}".as_ptr();
        assert!(unsafe { read_table(&[invalid]) }.is_none());
        let mut bad = text();
        bad.mode = 2;
        assert!(unsafe { read_table(&[numeric(), bad]) }.is_none());
        let mut bad = text();
        bad.numeric = Some(numeric_stub);
        assert!(unsafe { read_table(&[bad]) }.is_none());
        let mut bad = numeric();
        bad.mode = 1;
        assert!(unsafe { read_table(&[bad]) }.is_none());
        let mut bad = numeric();
        bad.schema = c"{}".as_ptr();
        assert!(unsafe { read_table(&[bad]) }.is_none());
        let mut bad = text();
        bad.prefix = c"/health".as_ptr();
        assert!(unsafe { read_table(&[bad]) }.is_none());
        let mut bad = numeric();
        bad.prefix = c"/x/../y".as_ptr();
        assert!(unsafe { read_table(&[bad]) }.is_none());
    }
    #[test]
    fn exact_schema() {
        let s = parse_schema(r#"{"type":"object","properties":{"x":{"type":"integer"},"ready":{"type":"boolean"},"w":{"type":"number"}},"required":["x","ready","w"],"additionalProperties":false}"#).unwrap();
        assert_eq!(
            parse_values(br#"{"x":-3,"ready":true,"w":1.25}"#, &s),
            Some(vec![(-3i64) as u64, 1, 1.25f64.to_bits()])
        );
        for body in [
            br#"{"x":3,"ready":true,"w":1,"x":4}"#.as_slice(),
            br#"{"x":3.0,"ready":true,"w":1}"#,
            br#"{"x":3,"ready":1,"w":1}"#,
            br#"{"x":3,"ready":true,"w":1,"z":0}"#,
            br#"{"x":3,"ready":true}"#,
        ] {
            assert!(parse_values(body, &s).is_none())
        }
    }
    #[test]
    fn nested_duplicate_and_zero_inactive() {
        let schema=parse_schema(r#"{"type":"object","properties":{"items":{"type":"array","items":{"type":"object","properties":{"x":{"type":"integer"}},"required":["x"],"additionalProperties":false},"minItems":2,"maxItems":2},"pick":{"anyOf":[{"type":"boolean"},{"type":"null"}]},"result":{"oneOf":[{"type":"object","properties":{"ok":{"type":"integer"}},"required":["ok"],"additionalProperties":false},{"type":"object","properties":{"err":{"type":"number"}},"required":["err"],"additionalProperties":false}]}},"required":["items","pick","result"],"additionalProperties":false}"#).unwrap();
        assert_eq!(
            parse_values(
                br#"{"items":[{"x":7},{"x":9}],"pick":null,"result":{"err":1.25}}"#,
                &schema
            ),
            Some(vec![7, 9, 0, 0, 0, 0, 1.25f64.to_bits()])
        );
        assert!(parse_values(
            br#"{"items":[{"x":7,"x":8},{"x":9}],"pick":null,"result":{"ok":1}}"#,
            &schema
        )
        .is_none());
        assert!(parse_values(
            br#"{"items":[{"x":7},{"x":9}],"pick":true,"result":{"ok":1,"err":2}}"#,
            &schema
        )
        .is_none());
    }
    #[test]
    fn bounded_sink() {
        let mut s = JsonSink::default();
        s.value(&"a".repeat(MAX_JSON));
        assert!(s.finish().is_none());
    }
}
