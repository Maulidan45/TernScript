//! Bounded native process input. Only compiler-generated native main supplies argv;
//! neither raw pointer nor process executable path is exposed to TernScript.
use std::{
    ffi::c_char,
    io::{self, Read},
    sync::OnceLock,
};
const MAX_ARGS: usize = 64;
const MAX_ARG_BYTES: usize = 16 * 1024;
const MAX_INPUT: usize = 64 * 1024;
static ARGS: OnceLock<Vec<String>> = OnceLock::new();

fn deny() -> ! {
    eprintln!("TERN-R0504: process input denied or invalid");
    std::process::exit(77)
}
fn checked_text(bytes: Vec<u8>) -> String {
    if bytes.contains(&0) {
        deny();
    }
    String::from_utf8(bytes).unwrap_or_else(|_| deny())
}
/// # Safety
/// The platform's C main ABI supplies argc and a valid argv array of argc
/// NUL-terminated strings plus sentinel. Only generated native main calls this.
#[cfg(not(windows))]
#[no_mangle]
pub unsafe extern "C" fn tern_io_init_args(argc: i32, argv: *const *const c_char) {
    if std::env::var("TERN_ALLOW_ARGS").as_deref() != Ok("1")
        || !(1..=MAX_ARGS as i32 + 1).contains(&argc)
        || argv.is_null()
    {
        deny();
    }
    let mut values = Vec::with_capacity(argc as usize - 1);
    let mut total = 0usize;
    // Skip argv[0]: no executable path is ever copied or exposed.
    for i in 1..argc as usize {
        let ptr = unsafe { *argv.add(i) };
        if ptr.is_null() {
            deny();
        }
        // SAFETY: OS-provided pointer to a NUL-terminated C string; bounded scan.
        let n = unsafe { libc::strnlen(ptr, MAX_ARG_BYTES + 1) };
        if n > MAX_ARG_BYTES || total.checked_add(n).is_none_or(|v| v > MAX_INPUT) {
            deny();
        }
        total += n;
        let bytes = unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), n) };
        values.push(checked_text(bytes.to_vec()));
    }
    if ARGS.set(values).is_err() {
        deny();
    }
}
/// Windows C main provides argc/argv, but the CRT narrow argv can lose
/// Unicode. Use the operating system's wide argument vector as exposed
/// by Rust std; preserve the same explicit operator grant and bounds.
/// Never expose entry 0, and fail closed if argument counts disagree.
/// # Safety
/// Generated native main calls this with its original argc/argv only.
#[cfg(windows)]
#[no_mangle]
pub unsafe extern "C" fn tern_io_init_args(argc: i32, argv: *const *const c_char) {
    if std::env::var("TERN_ALLOW_ARGS").as_deref() != Ok("1")
        || !(1..=MAX_ARGS as i32 + 1).contains(&argc)
        || argv.is_null()
    {
        deny();
    }
    let mut args = std::env::args_os();
    if args.next().is_none() {
        deny();
    }
    let mut values = Vec::with_capacity(argc as usize - 1);
    let mut total = 0usize;
    for arg in args {
        if values.len() >= MAX_ARGS {
            deny();
        }
        let value = arg.into_string().unwrap_or_else(|_| deny());
        let n = value.len();
        if n > MAX_ARG_BYTES
            || value.contains('\0')
            || total.checked_add(n).is_none_or(|v| v > MAX_INPUT)
        {
            deny();
        }
        total += n;
        values.push(value);
    }
    if values.len() + 1 != argc as usize || ARGS.set(values).is_err() {
        deny();
    }
}

fn args() -> &'static [String] {
    ARGS.get().map(Vec::as_slice).unwrap_or_else(|| deny())
}
#[no_mangle]
pub extern "C" fn tern_io_arg_count() -> i64 {
    args().len() as i64
}
#[no_mangle]
pub extern "C" fn tern_io_arg(index: i64) -> i64 {
    let index = usize::try_from(index).unwrap_or_else(|_| deny());
    let value = args().get(index).unwrap_or_else(|| deny());
    super::import_owned(value.clone())
}
#[no_mangle]
pub extern "C" fn tern_io_read_stdin() -> i64 {
    if std::env::var("TERN_ALLOW_STDIN").as_deref() != Ok("1") {
        deny();
    }
    let mut bytes = Vec::new();
    // Never retain input stream or arena lock while blocking on the OS.
    if io::stdin()
        .lock()
        .take(MAX_INPUT as u64 + 1)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() > MAX_INPUT
    {
        deny();
    }
    super::import_owned(checked_text(bytes))
}
