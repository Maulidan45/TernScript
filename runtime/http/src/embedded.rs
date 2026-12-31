//! Optional compile-time embedded UI for a strictly local, typed TernWeb app.
//! No dynamic asset path or runtime file reads; validated static C object table.
use std::{
    slice,
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
};
const MAX_ASSET: usize = 2 * 1024 * 1024;
const MAX_TOTAL: usize = 8 * 1024 * 1024;
#[derive(Clone, Copy)]
pub(super) enum Kind {
    Html,
    Css,
    Script,
    Wasm,
    Json,
}
impl Kind {
    pub(super) fn mime(self) -> &'static str {
        match self {
            Self::Html => "text/html; charset=utf-8",
            Self::Css => "text/css; charset=utf-8",
            Self::Script => "text/javascript; charset=utf-8",
            Self::Wasm => "application/wasm",
            Self::Json => "application/json",
        }
    }
}
#[repr(C)]
pub struct AssetEntry {
    id: i64,
    ptr: *const u8,
    len: i64,
}
struct Assets {
    bytes: [Option<&'static [u8]>; 7],
}
static ASSETS: OnceLock<Result<Assets, ()>> = OnceLock::new();
static INVALID: AtomicBool = AtomicBool::new(false);
#[derive(PartialEq, Eq)]
struct HostPolicy {
    host: String,
    origin: String,
}
impl HostPolicy {
    fn new(port: i64) -> Self {
        let host = format!("127.0.0.1:{port}");
        let origin = format!("http://{host}");
        Self { host, origin }
    }
    fn allows(
        &self,
        host: Option<&str>,
        origin: Option<&str>,
        site: Option<&str>,
        method: &str,
    ) -> bool {
        host == Some(self.host.as_str())
            && origin.is_none_or(|v| v == self.origin)
            && (method != "POST" || origin == Some(self.origin.as_str()))
            && site.is_none_or(|v| matches!(v, "same-origin" | "none"))
    }
}
static HOST: OnceLock<HostPolicy> = OnceLock::new();
pub(super) const CSP:&str="default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'";
/// # Safety
/// Table and bytes are immutable static compiler-provided objects and
/// remain valid for the life of the executable. No user-program pointer ABI.
#[no_mangle]
pub unsafe extern "C" fn tern_http_register_assets(table: *const AssetEntry, count: i64) {
    let result = (|| {
        if table.is_null() || !(6..=7).contains(&count) {
            return Err(());
        }
        let mut bytes = [None; 7];
        let mut total = 0usize;
        for e in unsafe { slice::from_raw_parts(table, count as usize) } {
            let i = usize::try_from(e.id).ok().filter(|&i| i < 7).ok_or(())?;
            let n = usize::try_from(e.len)
                .ok()
                .filter(|&n| n <= MAX_ASSET)
                .ok_or(())?;
            if e.ptr.is_null() || n == 0 || bytes[i].is_some() {
                return Err(());
            }
            total = total.checked_add(n).ok_or(())?;
            if total > MAX_TOTAL {
                return Err(());
            }
            let data = unsafe { slice::from_raw_parts(e.ptr, n) };
            if i == 3 {
                if !data.starts_with(b"\0asm\x01\0\0\0") {
                    return Err(());
                }
            } else if std::str::from_utf8(data).is_err() {
                return Err(());
            }
            if i == 6 && n > 65536 {
                return Err(());
            }
            bytes[i] = Some(data);
        }
        if (0..7).any(|i| i != 1 && bytes[i].is_none()) {
            return Err(());
        }
        Ok(Assets { bytes })
    })();
    if ASSETS.set(result).is_err() {
        INVALID.store(true, Ordering::Release);
    }
}
pub(super) fn registered() -> bool {
    ASSETS.get().is_some() || INVALID.load(Ordering::Acquire)
}
pub(super) fn activate(port: i64, protected: bool) -> bool {
    if !registered() {
        return true;
    }
    if protected
        || INVALID.load(Ordering::Acquire)
        || !matches!(ASSETS.get(), Some(Ok(_)))
        || std::env::var("TERN_ALLOW_EMBEDDED_UI").as_deref() != Ok("loopback")
    {
        return false;
    }
    let expected = HostPolicy::new(port);
    HOST.get_or_init(|| HostPolicy::new(port)) == &expected
}
pub(super) fn header_ok(
    host: Option<&str>,
    origin: Option<&str>,
    site: Option<&str>,
    method: &str,
) -> bool {
    let Some(expected) = HOST.get() else {
        return true;
    };
    expected.allows(host, origin, site, method)
}
pub(super) fn lookup(path: &str) -> Option<(&'static [u8], Kind)> {
    HOST.get()?;
    let Some(Ok(assets)) = ASSETS.get() else {
        return None;
    };
    let (i, kind) = match path {
        "/" | "/index.html" => (0, Kind::Html),
        "/style.css" => (1, Kind::Css),
        "/app.mjs" => (2, Kind::Script),
        "/app.wasm" => (3, Kind::Wasm),
        "/tern-host.mjs" => (4, Kind::Script),
        "/contract-client.mjs" => (5, Kind::Script),
        "/contracts.json" => (6, Kind::Json),
        _ => return None,
    };
    Some((assets.bytes[i]?, kind))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cached_origin_preserves_same_origin_boundary() {
        let policy = HostPolicy::new(8097);
        let host = Some("127.0.0.1:8097");
        let origin = Some("http://127.0.0.1:8097");
        assert!(policy.allows(host, None, None, "GET"));
        assert!(policy.allows(host, origin, Some("same-origin"), "POST"));
        assert!(!policy.allows(host, None, Some("same-origin"), "POST"));
        assert!(!policy.allows(host, Some("http://127.0.0.1:8098"), None, "GET"));
        assert!(!policy.allows(Some("evil.invalid"), origin, None, "GET"));
        assert!(!policy.allows(host, origin, Some("cross-site"), "POST"));
    }
}
