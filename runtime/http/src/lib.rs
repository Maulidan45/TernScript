//! Optional development HTTP host; loopback only, explicit per-run permission.
use std::ffi::{c_char, CStr};
fn serve_with(port: i64, path: &str, max: i64, body: impl Fn() -> Option<String>) -> i64 {
    if !(1024..=65535).contains(&port)
        || !(1..=10000).contains(&max)
        || path.len() > 128
        || !path.starts_with('/')
        || path == "/health"
        || path
            .bytes()
            .any(|b| !b.is_ascii_graphic() || b == b'?' || b == b'#')
    {
        eprintln!("TERN-R0101: invalid HTTP port, response size or request limit");
        return 64;
    }
    let addr = format!("127.0.0.1:{port}");
    if std::env::var("TERN_ALLOW_LISTEN").ok().as_deref() != Some(&addr) {
        eprintln!("TERN-R0102: listening permission denied ({addr})");
        return 77;
    }
    typed::serve_loop(&addr, max, false, |req| {
        let (status, value) = if req.method != "GET" {
            (405, "Method not allowed".to_owned())
        } else if req.target == "/health" {
            (200, "OK".into())
        } else if req.target == path {
            match body() {
                Some(s) if s.len() <= 65536 => (200, s),
                _ => (500, "Invalid handler response".into()),
            }
        } else {
            (404, "Not found".into())
        };
        (status, value.into_bytes(), false)
    })
}
/// # Safety
/// body must be a valid NUL-terminated UTF-8 string pointer for this call.
/// Only the TernScript compiler passes static strings into this ABI.
#[no_mangle]
pub unsafe extern "C" fn tern_http_serve(port: i64, body: *const c_char, max: i64) -> i64 {
    if body.is_null() {
        return 64;
    }
    std::panic::catch_unwind(|| match CStr::from_ptr(body).to_str() {
        Ok(body) if body.len() <= 65536 => serve_with(port, "/", max, || Some(body.to_owned())),
        Ok(_) => 64,
        Err(_) => 64,
    })
    .unwrap_or(70)
}

/// Denial from the executable's compile-time manifest port allowlist.
#[no_mangle]
pub extern "C" fn tern_http_denied(port: i64) -> i64 {
    eprintln!("TERN-R0104: port {port} not granted by compiled manifest");
    77
}

/// # Safety
/// path is static valid UTF-8; handler is a compiler-checked no-argument function
/// returning a static NUL-terminated UTF-8 string. No request pointers cross the ABI.
#[no_mangle]
pub unsafe extern "C" fn tern_http_route(
    port: i64,
    path: *const c_char,
    handler: extern "C" fn() -> *const c_char,
    max: i64,
) -> i64 {
    if path.is_null() {
        return 64;
    }
    std::panic::catch_unwind(|| match CStr::from_ptr(path).to_str() {
        Ok(path) => serve_with(port, path, max, || {
            let ptr = handler();
            if ptr.is_null() {
                return None;
            }
            CStr::from_ptr(ptr).to_str().ok().map(str::to_owned)
        }),
        Err(_) => 64,
    })
    .unwrap_or(70)
}
/// C ABI response output owned by the runtime. Body remains a static TernScript string.
#[repr(C)]
pub struct ApiResponse {
    status: i64,
    body: *const c_char,
    kind: i64,
    value: i64,
}
type ApiHandler = extern "C" fn(*mut ApiResponse, i64);
fn parse_id(path: &str, prefix: &str) -> Result<i64, u16> {
    let Some(rest) = path.strip_prefix(prefix).and_then(|p| p.strip_prefix('/')) else {
        return Err(404);
    };
    if rest.is_empty() || rest.len() > 19 || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return Err(400);
    }
    if rest.len() > 1 && rest.starts_with('0') {
        return Err(400);
    }
    rest.parse::<i64>().map_err(|_| 400)
}
fn api_response(handler: ApiHandler, id: i64) -> (u16, String, &'static str) {
    let mut out = ApiResponse {
        status: 500,
        body: std::ptr::null(),
        kind: 0,
        value: 0,
    };
    handler(&mut out, id);
    let bad = || {
        (
            500,
            "Invalid handler response".to_owned(),
            "text/plain; charset=utf-8",
        )
    };
    if !((200..=299).contains(&out.status) || (400..=599).contains(&out.status))
        || out.status == 204
        || out.status == 205
    {
        return bad();
    }
    if out.kind == 2 {
        return (out.status as u16, out.value.to_string(), "application/json");
    }
    if out.body.is_null() {
        return bad();
    }
    // SAFETY: typed handler adapter returns only a static checked String.
    let Ok(text) = unsafe { CStr::from_ptr(out.body) }.to_str() else {
        return bad();
    };
    if text.len() > 65536 {
        return bad();
    }
    let (body, content) = match out.kind {
        0 => (text.to_owned(), "text/plain; charset=utf-8"),
        1 => {
            if tern_json_core::strict_value(text.as_bytes()).is_none() {
                return bad();
            }
            (text.to_owned(), "application/json")
        }
        3 => {
            if text.len() > 256 {
                return bad();
            }
            let mut obj = serde_json::Map::new();
            obj.insert(text.into(), serde_json::Value::from(out.value));
            let Ok(body) = serde_json::to_string(&obj) else {
                return bad();
            };
            (body, "application/json")
        }
        _ => return bad(),
    };
    (out.status as u16, body, content)
}
fn serve_api(port: i64, prefix: &str, handler: ApiHandler, max: i64) -> i64 {
    if !(1024..=65535).contains(&port)
        || !(1..=10000).contains(&max)
        || prefix.len() > 128
        || !prefix.starts_with('/')
        || prefix.ends_with('/')
        || prefix == "/health"
        || prefix
            .bytes()
            .any(|b| !b.is_ascii_graphic() || b == b'?' || b == b'#')
    {
        eprintln!("TERN-R0101: invalid API route configuration");
        return 64;
    }
    let addr = format!("127.0.0.1:{port}");
    if std::env::var("TERN_ALLOW_LISTEN").ok().as_deref() != Some(&addr) {
        return tern_http_denied(port);
    }
    typed::serve_loop(&addr, max, false, |req| {
        let (status, value, content) = if req.method != "GET" {
            (
                405,
                "Method not allowed".to_owned(),
                "text/plain; charset=utf-8",
            )
        } else if req.target == "/health" {
            (200, "OK".into(), "text/plain; charset=utf-8")
        } else {
            match parse_id(&req.target, prefix) {
                Ok(id) => api_response(handler, id),
                Err(404) => (404, "Not found".into(), "text/plain; charset=utf-8"),
                Err(_) => (400, "Invalid path id".into(), "text/plain; charset=utf-8"),
            }
        };
        (status, value.into_bytes(), content == "application/json")
    })
}
/// # Safety
/// prefix is a static valid UTF-8 string; handler is a compiler-generated C ABI adapter
/// which accepts a checked path Int, writes ApiResponse, and never escapes the output pointer.
#[no_mangle]
pub unsafe extern "C" fn tern_http_api(
    port: i64,
    prefix: *const c_char,
    handler: ApiHandler,
    max: i64,
) -> i64 {
    if prefix.is_null() {
        return 64;
    }
    std::panic::catch_unwind(|| match CStr::from_ptr(prefix).to_str() {
        Ok(p) => serve_api(port, p, handler, max),
        Err(_) => 64,
    })
    .unwrap_or(70)
}

mod admission;
mod auth;
mod embedded;
#[cfg(unix)]
mod shutdown;
#[cfg(windows)]
#[path = "shutdown_windows.rs"]
mod shutdown;
mod transport;
mod typed;
#[cfg(unix)]
mod wake;
