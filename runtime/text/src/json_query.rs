//! Bounded native JSON queries on copied affine Text, not a persistent handle.
use serde_json::Value;
use std::ffi::{c_char, CStr};
use tern_json_core::strict_value;

const MAX_BYTES: usize = 64 * 1024;
const MAX_PATH: usize = 256;
const MAX_SEGMENTS: usize = 16;

fn deny() -> ! {
    eprintln!("TERN-R0505: invalid JSON document, path, type or limit");
    std::process::exit(75)
}
fn parse(handle: i64) -> Option<Value> {
    let bytes = super::try_copy_bounded(handle, MAX_BYTES)?;
    strict_value(bytes.as_bytes())
}
// Decode the entire pointer first, including segments after a missing key.
// No URI percent decoding or extension to RFC 6901 escape semantics.
fn segments(path: &str) -> Option<Vec<String>> {
    if path.len() > MAX_PATH || path.contains('\0') {
        return None;
    }
    if path.is_empty() {
        return Some(Vec::new());
    }
    let mut parts = Vec::new();
    for part in path.strip_prefix('/')?.split('/') {
        if parts.len() == MAX_SEGMENTS {
            return None;
        }
        let mut decoded = String::new();
        let mut chars = part.chars();
        while let Some(c) = chars.next() {
            if c == '~' {
                decoded.push(match chars.next()? {
                    '0' => '~',
                    '1' => '/',
                    _ => return None,
                });
            } else {
                decoded.push(c);
            }
        }
        parts.push(decoded);
    }
    Some(parts)
}
fn locate<'a>(mut v: &'a Value, parts: &[String]) -> Result<Option<&'a Value>, ()> {
    for key in parts {
        v = match v {
            Value::Object(fields) => match fields.get(key) {
                Some(next) => next,
                None => return Ok(None),
            },
            Value::Array(items) => {
                if key.is_empty()
                    || (key.len() > 1 && key.starts_with('0'))
                    || !key.bytes().all(|b| b.is_ascii_digit())
                {
                    return Err(());
                }
                let i = key.parse::<usize>().map_err(|_| ())?;
                match items.get(i) {
                    Some(next) => next,
                    None => return Ok(None),
                }
            }
            _ => return Ok(None),
        };
    }
    Ok(Some(v))
}
/// Safety: ptr is a valid compiler-provided NUL-terminated string.
unsafe fn pointer(ptr: *const c_char) -> Vec<String> {
    if ptr.is_null() {
        deny();
    }
    #[cfg(not(windows))]
    let n = unsafe { libc::strnlen(ptr, MAX_PATH + 1) };
    #[cfg(windows)]
    let n = {
        // The compiler supplies a valid NUL-terminated static string.
        // Inspect at most MAX_PATH+1 bytes, never scan past the first NUL.
        let mut n = 0;
        while n <= MAX_PATH && unsafe { ptr.add(n).read() } != 0 {
            n += 1;
        }
        n
    };
    if n > MAX_PATH {
        deny();
    }
    let raw = unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .unwrap_or_else(|_| deny());
    segments(raw).unwrap_or_else(|| deny())
}
#[no_mangle]
pub extern "C" fn tern_json_valid(handle: i64) -> i32 {
    i32::from(parse(handle).is_some())
}
/// # Safety
/// path is a valid compiler-provided NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_json_exists(handle: i64, path: *const c_char) -> i32 {
    let root = parse(handle).unwrap_or_else(|| deny());
    let path = unsafe { pointer(path) };
    i32::from(locate(&root, &path).unwrap_or_else(|_| deny()).is_some())
}
fn projected<T>(handle: i64, path: Vec<String>, f: impl FnOnce(&Value) -> Option<T>) -> T {
    let root = parse(handle).unwrap_or_else(|| deny());
    let value = locate(&root, &path)
        .unwrap_or_else(|_| deny())
        .unwrap_or_else(|| deny());
    f(value).unwrap_or_else(|| deny())
}
/// # Safety
/// path is a valid static NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_json_is_null(handle: i64, path: *const c_char) -> i32 {
    i32::from(projected(handle, unsafe { pointer(path) }, |v| {
        Some(v.is_null())
    }))
}
/// # Safety
/// path is a valid static NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_json_get_int(handle: i64, path: *const c_char) -> i64 {
    projected(handle, unsafe { pointer(path) }, Value::as_i64)
}
/// # Safety
/// path is a valid static NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_json_get_float(handle: i64, path: *const c_char) -> f64 {
    projected(handle, unsafe { pointer(path) }, |v| {
        v.as_f64().filter(|n| n.is_finite())
    })
}
/// # Safety
/// path is a valid static NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_json_get_bool(handle: i64, path: *const c_char) -> i32 {
    i32::from(projected(handle, unsafe { pointer(path) }, Value::as_bool))
}
/// # Safety
/// path is a valid static NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_json_get_text(handle: i64, path: *const c_char) -> i64 {
    let value = projected(handle, unsafe { pointer(path) }, |v| {
        v.as_str()
            .filter(|s| !s.contains('\0') && s.len() <= MAX_BYTES)
            .map(str::to_owned)
    });
    super::import_owned(value)
}
/// # Safety
/// path is a valid static NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_json_size(handle: i64, path: *const c_char) -> i64 {
    projected(handle, unsafe { pointer(path) }, |v| match v {
        Value::Array(a) => Some(a.len() as i64),
        Value::Object(o) => Some(o.len() as i64),
        _ => None,
    })
}
#[no_mangle]
pub extern "C" fn tern_json_quote(handle: i64) -> i64 {
    let text = super::try_copy_bounded(handle, MAX_BYTES).unwrap_or_else(|| deny());
    let quoted = serde_json::to_string(&text).unwrap_or_else(|_| deny());
    if quoted.len() > MAX_BYTES {
        deny();
    }
    super::import_owned(quoted)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pointer_escapes_and_bounds() {
        assert_eq!(segments("").unwrap(), Vec::<String>::new());
        assert_eq!(segments("/a~1b/~0//~01").unwrap(), ["a/b", "~", "", "~1"]);
        for invalid in ["x", "/~", "/~2", "/a\0b"] {
            assert!(segments(invalid).is_none());
        }
        assert!(segments(&"/x".repeat(17)).is_none());
        assert!(segments(&format!("/{}", "x".repeat(256))).is_none());
    }
    #[test]
    fn lookup_distinguishes_missing_null_and_bad_index() {
        let v = strict_value(br#"{"a":[null,1],"01":true,"":0}"#).unwrap();
        assert!(locate(&v, &segments("/a/0").unwrap())
            .unwrap()
            .unwrap()
            .is_null());
        assert!(locate(&v, &segments("/a/2").unwrap()).unwrap().is_none());
        assert!(locate(&v, &segments("/a/01").unwrap()).is_err());
        assert!(locate(&v, &segments("/01").unwrap())
            .unwrap()
            .unwrap()
            .as_bool()
            .unwrap());
        assert_eq!(
            locate(&v, &segments("/").unwrap())
                .unwrap()
                .unwrap()
                .as_i64(),
            Some(0)
        );
    }
}
