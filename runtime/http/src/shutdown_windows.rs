//! Windows-only scoped console Ctrl+C/Ctrl+Break handler. It never dynamically
//! changes other application handlers, and does no I/O in the callback.
use std::{
    ffi::OsStr,
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::Win32::System::Console::{SetConsoleCtrlHandler, CTRL_BREAK_EVENT, CTRL_C_EVENT};
static INSTALLED: AtomicBool = AtomicBool::new(false);
static REQUESTED: AtomicBool = AtomicBool::new(false);
unsafe extern "system" fn request_shutdown(kind: u32) -> i32 {
    if matches!(kind, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
        REQUESTED.store(true, Ordering::Relaxed);
        1
    } else {
        0
    }
}
pub(super) struct Graceful;
impl Graceful {
    pub(super) fn configure() -> Result<Option<Self>, i64> {
        match std::env::var_os("TERN_HTTP_GRACEFUL").as_deref() {
            None => Ok(None),
            Some(s) if s == OsStr::new("1") => {
                if INSTALLED
                    .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                    .is_err()
                {
                    return Err(69);
                }
                REQUESTED.store(false, Ordering::Relaxed);
                // SAFETY: static callback with correct ABI and no borrowed state.
                if unsafe { SetConsoleCtrlHandler(Some(request_shutdown), 1) } == 0 {
                    INSTALLED.store(false, Ordering::Release);
                    return Err(69);
                }
                Ok(Some(Self))
            }
            Some(_) => Err(64),
        }
    }
    pub(super) fn requested(&self) -> bool {
        REQUESTED.load(Ordering::Relaxed)
    }
}
impl Drop for Graceful {
    fn drop(&mut self) {
        // SAFETY: remove only the same callback that was installed by configure.
        if unsafe { SetConsoleCtrlHandler(Some(request_shutdown), 0) } == 0 {
            std::process::exit(69)
        }
        INSTALLED.store(false, Ordering::Release);
    }
}
pub(super) fn requested(graceful: Option<&Graceful>) -> bool {
    graceful.is_some_and(Graceful::requested)
}
