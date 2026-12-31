//! Opt-in process-wide Linux SIGINT/SIGTERM handling scoped to one serve call.
//! The signal handler only writes a lock-free AtomicBool. No I/O, heap or lock.
use std::{
    ffi::OsStr,
    io,
    mem::MaybeUninit,
    ptr,
    sync::atomic::{AtomicBool, Ordering},
};

static INSTALLED: AtomicBool = AtomicBool::new(false);
static REQUESTED: AtomicBool = AtomicBool::new(false);

extern "C" fn request_shutdown(_: libc::c_int) {
    REQUESTED.store(true, Ordering::Relaxed);
}

pub(super) struct Graceful {
    previous_term: libc::sigaction,
    previous_int: libc::sigaction,
}
impl Graceful {
    pub(super) fn configure() -> Result<Option<Self>, i64> {
        match std::env::var_os("TERN_HTTP_GRACEFUL").as_deref() {
            None => Ok(None),
            Some(v) if v == OsStr::new("1") => Self::install().map(Some).map_err(|_| {
                eprintln!("TERN-R0107: cannot install graceful HTTP shutdown handler");
                69
            }),
            Some(_) => {
                eprintln!(
                    "TERN-R0107: invalid HTTP graceful shutdown setting (expected 1 or unset)"
                );
                Err(64)
            }
        }
    }

    fn install() -> io::Result<Self> {
        if INSTALLED
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(io::Error::other("another graceful server is active"));
        }
        REQUESTED.store(false, Ordering::Relaxed);
        // SAFETY: sigaction is a C POD struct; zero initialization is valid on
        // supported Linux targets. sigemptyset initializes its signal mask.
        let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
        action.sa_sigaction = request_shutdown as *const () as usize;
        // SA_RESTART where supported; bounded socket IO also retries EINTR
        // against its original elapsed deadline.
        action.sa_flags = libc::SA_RESTART;
        // SAFETY: action.sa_mask is valid writable storage.
        if unsafe { libc::sigemptyset(&mut action.sa_mask) } != 0 {
            INSTALLED.store(false, Ordering::Release);
            return Err(io::Error::last_os_error());
        }
        let previous_term = match install_one(libc::SIGTERM, &action) {
            Ok(previous) => previous,
            Err(e) => {
                INSTALLED.store(false, Ordering::Release);
                return Err(e);
            }
        };
        match install_one(libc::SIGINT, &action) {
            Ok(previous_int) => Ok(Self {
                previous_term,
                previous_int,
            }),
            Err(e) => {
                restore_one(libc::SIGTERM, &previous_term);
                INSTALLED.store(false, Ordering::Release);
                Err(e)
            }
        }
    }

    pub(super) fn requested(&self) -> bool {
        REQUESTED.load(Ordering::Relaxed)
    }
}

fn install_one(signal: libc::c_int, action: &libc::sigaction) -> io::Result<libc::sigaction> {
    let mut previous = MaybeUninit::<libc::sigaction>::uninit();
    // SAFETY: valid signal number supplied by install(), action is initialized,
    // previous is writable storage. Only read it if sigaction succeeds.
    if unsafe { libc::sigaction(signal, action, previous.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { previous.assume_init() })
}

fn restore_one(signal: libc::c_int, previous: &libc::sigaction) {
    // SAFETY: previous is the action returned by successful sigaction for the
    // same signal. No output is needed. This executes outside the handler.
    if unsafe { libc::sigaction(signal, previous, ptr::null_mut()) } != 0 {
        // A failure means the scoped disposition cannot be restored safely.
        // Fail closed rather than returning to unrelated application code.
        eprintln!("TERN-R0107: cannot restore HTTP shutdown signal disposition");
        std::process::exit(69);
    }
}
impl Drop for Graceful {
    fn drop(&mut self) {
        restore_one(libc::SIGINT, &self.previous_int);
        restore_one(libc::SIGTERM, &self.previous_term);
        INSTALLED.store(false, Ordering::Release);
    }
}
pub(super) fn requested(graceful: Option<&Graceful>) -> bool {
    graceful.is_some_and(Graceful::requested)
}
