//! Bounded, uniquely owned UTF-8 handles. Handles are not addresses.
//! Only compiler-generated FFI can create/use them; stale handles trap.
#[cfg(not(windows))]
mod async_fs;
#[cfg(not(windows))]
mod fs_read;
mod io_input;
mod json_query;
pub mod list;
use std::{
    collections::BTreeMap,
    ffi::{c_char, CStr},
    sync::{Mutex, MutexGuard, OnceLock},
};
const MAX_TEXT: usize = 1024 * 1024;
const MAX_BYTES: usize = 64 * MAX_TEXT;
const MAX_LIVE: usize = 1024;
#[derive(Default)]
struct Arena {
    next: i64,
    bytes: usize,
    values: BTreeMap<i64, String>,
}
static ARENA: OnceLock<Mutex<Arena>> = OnceLock::new();
fn stop(message: &str) -> ! {
    eprintln!("TERN-R0501: {message}");
    std::process::exit(75)
}
fn arena() -> MutexGuard<'static, Arena> {
    ARENA
        .get_or_init(|| Mutex::new(Arena::default()))
        .lock()
        .unwrap_or_else(|_| stop("text runtime poisoned"))
}
fn get(a: &Arena, id: i64) -> &str {
    a.values
        .get(&id)
        .map(String::as_str)
        .unwrap_or_else(|| stop("invalid or released Text handle"))
}
fn fits(a: &Arena, n: usize) {
    if n > MAX_TEXT || a.bytes.checked_add(n).is_none_or(|v| v > MAX_BYTES) {
        stop("Text payload budget exceeded");
    }
}
fn insert(a: &mut Arena, s: String) -> i64 {
    fits(a, s.len());
    if a.values.len() >= MAX_LIVE {
        stop("too many live Text owners")
    }
    a.next = a
        .next
        .checked_add(1)
        .unwrap_or_else(|| stop("Text handle space exhausted"));
    let id = a.next;
    a.bytes += s.len();
    a.values.insert(id, s);
    id
}
/// # Safety
/// Compiler passes a valid static NUL-terminated UTF-8 string.
unsafe fn input<'a>(ptr: *const c_char) -> &'a str {
    if ptr.is_null() {
        stop("null Text input")
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .unwrap_or_else(|_| stop("invalid UTF-8"))
}
/// # Safety
/// Input must be a valid, NUL-terminated static UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_text_new(ptr: *const c_char) -> i64 {
    let s = unsafe { input(ptr) };
    let mut a = arena();
    fits(&a, s.len());
    insert(&mut a, s.to_owned())
}
// Canonical non-allocating parse of a named live Text. Content errors are
// optional absence, distinct from invalid/stale handles (which still trap).
// Strict finite decimal/scientific conversion with the same bounded grammar
// as the browser host. Reject underflow of a nonzero mantissa rather than
// returning a silently rounded zero; preserve signed zero when requested.
fn parse_float(s: &str) -> Option<f64> {
    let b = s.as_bytes();
    if b.is_empty() || b.len() > 128 {
        return None;
    }
    let mut i = usize::from(b[0] == b'-');
    match b.get(i).copied()? {
        b'0' => {
            i += 1;
            if b.get(i).is_some_and(u8::is_ascii_digit) {
                return None;
            }
        }
        b'1'..=b'9' => {
            i += 1;
            while b.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
        }
        _ => return None,
    }
    if b.get(i) == Some(&b'.') {
        i += 1;
        let start = i;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == start {
            return None;
        }
    }
    let mantissa_end = i;
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let start = i;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == start {
            return None;
        }
    }
    if i != b.len() {
        return None;
    }
    let v = s.parse::<f64>().ok()?;
    if !v.is_finite() || (v == 0.0 && b[..mantissa_end].iter().any(|c| matches!(c, b'1'..=b'9'))) {
        return None;
    }
    Some(v)
}
#[no_mangle]
pub extern "C" fn tern_text_parse_float_valid(id: i64) -> i64 {
    i64::from(parse_float(get(&arena(), id)).is_some())
}
#[no_mangle]
pub extern "C" fn tern_text_parse_float_value(id: i64) -> f64 {
    parse_float(get(&arena(), id)).unwrap_or(0.0)
}
fn parse_int(s: &str) -> Option<i64> {
    if s == "0" {
        return Some(0);
    }
    if s.is_empty() || s.len() > 20 {
        return None;
    }
    let digits = s.strip_prefix('-').unwrap_or(s);
    if digits.is_empty()
        || !matches!(digits.as_bytes()[0], b'1'..=b'9')
        || !digits.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    s.parse().ok()
}
#[no_mangle]
pub extern "C" fn tern_text_from_int(value: i64) -> i64 {
    insert(&mut arena(), value.to_string())
}
#[no_mangle]
pub extern "C" fn tern_text_from_bool(value: i64) -> i64 {
    let value = match value {
        0 => "false",
        1 => "true",
        _ => stop("invalid Bool conversion word"),
    };
    insert(&mut arena(), value.to_owned())
}
#[no_mangle]
pub extern "C" fn tern_text_parse_int_valid(id: i64) -> i64 {
    i64::from(parse_int(get(&arena(), id)).is_some())
}
#[no_mangle]
pub extern "C" fn tern_text_parse_int_value(id: i64) -> i64 {
    parse_int(get(&arena(), id)).unwrap_or(0)
}
#[no_mangle]
pub extern "C" fn tern_text_parse_bool_word(id: i64) -> i64 {
    match get(&arena(), id) {
        "false" => 0,
        "true" => 1,
        _ => 2,
    }
}
#[no_mangle]
pub extern "C" fn tern_text_trim(id: i64) -> i64 {
    let mut a = arena();
    let s = get(&a, id).trim_matches([' ', '\t', '\r', '\n']);
    fits(&a, s.len());
    let s = s.to_owned();
    insert(&mut a, s)
}
#[no_mangle]
pub extern "C" fn tern_text_clone(id: i64) -> i64 {
    let mut a = arena();
    let s = get(&a, id);
    fits(&a, s.len());
    let s = s.to_owned();
    insert(&mut a, s)
}
#[no_mangle]
pub extern "C" fn tern_text_bytes(id: i64) -> i64 {
    get(&arena(), id).len() as i64
}
#[no_mangle]
pub extern "C" fn tern_text_chars(id: i64) -> i64 {
    get(&arena(), id).chars().count() as i64
}
/// # Safety
/// Input must be a valid, NUL-terminated static UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_text_equals(id: i64, ptr: *const c_char) -> i32 {
    i32::from(get(&arena(), id) == unsafe { input(ptr) })
}
/// # Safety
/// Input must be a valid, NUL-terminated static UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_text_append(id: i64, ptr: *const c_char) {
    let suffix = unsafe { input(ptr) };
    let mut a = arena();
    let old = get(&a, id).len();
    if old.checked_add(suffix.len()).is_none_or(|v| v > MAX_TEXT) {
        stop("Text size limit exceeded")
    }
    fits(&a, suffix.len());
    let s = a.values.get_mut(&id).unwrap();
    // Avoid geometric over-allocation. The budget is logical payload bytes, not process RSS.
    s.try_reserve_exact(suffix.len())
        .unwrap_or_else(|_| stop("Text allocation failed"));
    s.push_str(suffix);
    a.bytes += suffix.len();
}
/// # Safety
/// Input must be a valid, NUL-terminated static UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_text_contains(id: i64, ptr: *const c_char) -> i32 {
    i32::from(get(&arena(), id).contains(unsafe { input(ptr) }))
}
/// # Safety
/// Input must be a valid, NUL-terminated static UTF-8 string.
/// Returns Unicode scalar index (not byte index), or -1.
#[no_mangle]
pub unsafe extern "C" fn tern_text_find(id: i64, ptr: *const c_char) -> i64 {
    let a = arena();
    let s = get(&a, id);
    s.find(unsafe { input(ptr) })
        .map_or(-1, |offset| s[..offset].chars().count() as i64)
}
#[no_mangle]
pub extern "C" fn tern_text_slice(id: i64, start: i64, end: i64) -> i64 {
    let mut a = arena();
    let s = get(&a, id);
    if start < 0 || end < start {
        stop("Text slice out of bounds");
    }
    let boundary = |index: i64| {
        let index = usize::try_from(index).unwrap_or_else(|_| stop("Text slice out of bounds"));
        s.char_indices()
            .map(|(offset, _)| offset)
            .chain(std::iter::once(s.len()))
            .nth(index)
            .unwrap_or_else(|| stop("Text slice out of bounds"))
    };
    let part = &s[boundary(start)..boundary(end)];
    fits(&a, part.len());
    let part = part.to_owned();
    insert(&mut a, part)
}
#[no_mangle]
pub extern "C" fn tern_text_concat(left: i64, right: i64) -> i64 {
    let mut a = arena();
    let lhs = get(&a, left);
    let rhs = get(&a, right);
    let len = lhs
        .len()
        .checked_add(rhs.len())
        .unwrap_or_else(|| stop("Text size limit exceeded"));
    fits(&a, len);
    let mut result = String::new();
    result
        .try_reserve_exact(len)
        .unwrap_or_else(|_| stop("Text allocation failed"));
    result.push_str(lhs);
    result.push_str(rhs);
    insert(&mut a, result)
}
#[no_mangle]
pub extern "C" fn tern_text_append_text(id: i64, suffix: i64) {
    let mut a = arena();
    let old = get(&a, id).len();
    let suffix = get(&a, suffix);
    let len = suffix.len();
    if old.checked_add(len).is_none_or(|v| v > MAX_TEXT) {
        stop("Text size limit exceeded");
    }
    fits(&a, len);
    // Snapshot the bounded suffix before mutating. Self-append is defined.
    let suffix = suffix.to_owned();
    let value = a.values.get_mut(&id).unwrap();
    value
        .try_reserve_exact(len)
        .unwrap_or_else(|_| stop("Text allocation failed"));
    value.push_str(&suffix);
    a.bytes += len;
}
/// # Safety
/// Needle and replacement must be valid NUL-terminated static UTF-8 strings.
#[no_mangle]
pub unsafe extern "C" fn tern_text_replace(
    id: i64,
    needle: *const c_char,
    replacement: *const c_char,
) -> i64 {
    let needle = unsafe { input(needle) };
    let replacement = unsafe { input(replacement) };
    let mut a = arena();
    let s = get(&a, id);
    let matches = s.matches(needle).count();
    let removed = matches
        .checked_mul(needle.len())
        .unwrap_or_else(|| stop("Text size limit exceeded"));
    let added = matches
        .checked_mul(replacement.len())
        .unwrap_or_else(|| stop("Text size limit exceeded"));
    let len = s
        .len()
        .checked_sub(removed)
        .and_then(|x| x.checked_add(added))
        .unwrap_or_else(|| stop("Text size limit exceeded"));
    fits(&a, len);
    let mut result = String::new();
    result
        .try_reserve_exact(len)
        .unwrap_or_else(|_| stop("Text allocation failed"));
    let mut previous = 0;
    for (offset, part) in s.match_indices(needle) {
        result.push_str(&s[previous..offset]);
        result.push_str(replacement);
        previous = offset + part.len();
    }
    result.push_str(&s[previous..]);
    insert(&mut a, result)
}
/// Internal combined-runtime bridge. Copy a bounded value while the registry
/// is locked and return independent Rust storage; the caller cannot retain
/// a reference into the arena, and can enter a different runtime lock safely.
fn try_copy_bounded(id: i64, max: usize) -> Option<String> {
    let a = arena();
    let value = get(&a, id);
    (value.len() <= max).then(|| value.to_owned())
}
pub fn copy_bounded(id: i64, max: usize) -> String {
    try_copy_bounded(id, max).unwrap_or_else(|| stop("Text bridge payload exceeds budget"))
}
/// Transfer independent Rust storage to a fresh unique Text owner.
/// No raw pointer or borrowed SQLite row enters the registry.
pub fn import_owned(value: String) -> i64 {
    if value.contains('\0') {
        stop("NUL is not supported in Text");
    }
    insert(&mut arena(), value)
}
/// # Safety
/// Compiler-generated HTTP adapter passes a valid readable UTF-8 byte span.
/// The data is copied; no request pointer is retained.
#[no_mangle]
pub unsafe extern "C" fn tern_text_from_bytes(ptr: *const u8, len: i64) -> i64 {
    let len = usize::try_from(len).unwrap_or_else(|_| stop("invalid Text byte length"));
    if ptr.is_null() || len > MAX_TEXT {
        stop("invalid Text input");
    }
    let s = std::str::from_utf8(unsafe { std::slice::from_raw_parts(ptr, len) })
        .unwrap_or_else(|_| stop("invalid UTF-8"));
    if s.contains('\0') {
        stop("NUL is not supported in Text");
    }
    let mut a = arena();
    fits(&a, len);
    insert(&mut a, s.to_owned())
}
/// # Safety
/// Writer must be the trusted synchronous JSON serializer; it must not retain
/// the byte pointer or re-enter the Text registry. Sink is its exclusive context.
#[no_mangle]
pub unsafe extern "C" fn tern_text_emit(
    id: i64,
    sink: *mut std::ffi::c_void,
    writer: unsafe extern "C" fn(*mut std::ffi::c_void, *const u8, i64),
) {
    let a = arena();
    let s = get(&a, id);
    unsafe { writer(sink, s.as_ptr(), s.len() as i64) };
}
#[cfg(not(windows))]
extern "C" {
    fn printf(format: *const c_char, ...) -> i32;
}
#[cfg(windows)]
extern "C" {
    fn fflush(stream: *mut std::ffi::c_void) -> i32;
}
#[no_mangle]
pub extern "C" fn tern_text_print(id: i64) {
    let a = arena();
    let s = get(&a, id);
    #[cfg(windows)]
    {
        // Rust stdout writes Unicode through WriteConsoleW when attached to a
        // Windows console, UTF-8 bytes to a redirected file/pipe. Flush the
        // C stdout stream first to preserve mixed scalar/Text output order.
        use std::io::{self, Write};
        let mut out = io::stdout().lock();
        if unsafe { fflush(std::ptr::null_mut()) } != 0
            || out.write_all(s.as_bytes()).is_err()
            || out.write_all(b"\n").is_err()
            || out.flush().is_err()
        {
            eprintln!("TERN-R0505: output failed");
            std::process::exit(74);
        }
    }
    // Fixed format, bounded byte length; same libc stream as ordinary print.
    #[cfg(not(windows))]
    unsafe {
        printf(
            c"%.*s\n".as_ptr(),
            s.len() as i32,
            if s.is_empty() {
                c"".as_ptr().cast::<u8>()
            } else {
                s.as_ptr()
            },
        );
    }
}
#[no_mangle]
pub extern "C" fn tern_text_drop(id: i64) {
    if id == 0 {
        return;
    }
    let mut a = arena();
    let s = a
        .values
        .remove(&id)
        .unwrap_or_else(|| stop("double release or invalid Text handle"));
    a.bytes -= s.len();
}
#[no_mangle]
pub extern "C" fn tern_text_live() -> i64 {
    arena().values.len() as i64
}
#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn handles_are_unique_and_utf8() {
        let a = unsafe { tern_text_new(c"Halo 🌊".as_ptr()) };
        let b = tern_text_clone(a);
        assert_ne!(a, b);
        assert_eq!(tern_text_bytes(a), 9);
        assert_eq!(tern_text_chars(a), 6);
        unsafe {
            tern_text_append(b, c"!".as_ptr());
        }
        assert_eq!(tern_text_bytes(b), 10);
        assert_eq!(tern_text_bytes(a), 9);
        tern_text_drop(a);
        tern_text_drop(b);
        tern_text_drop(0);
        assert_eq!(tern_text_live(), 0);
        let c = unsafe { tern_text_new(c"".as_ptr()) };
        assert!(c > b);
        tern_text_drop(c);
    }
}
