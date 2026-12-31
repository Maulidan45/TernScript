//! Bounded asynchronous integer input from the existing strictly granted private-file policy.
//! Jobs run on at most eight detached bounded workers. Cancellation discards
//! results and never joins a worker on the cooperative task scheduler. The
//! worker permit remains held until its disk read returns, even after cancel.
use std::{
    collections::BTreeMap,
    ffi::{c_char, CStr},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
const MAX_WORKERS: usize = 8;
static ACTIVE: AtomicUsize = AtomicUsize::new(0);
struct Permit;
impl Permit {
    fn reserve() -> Option<Self> {
        ACTIVE
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                (n < MAX_WORKERS).then_some(n + 1)
            })
            .ok()?;
        Some(Self)
    }
}
impl Drop for Permit {
    fn drop(&mut self) {
        ACTIVE.fetch_sub(1, Ordering::AcqRel);
    }
}
enum Outcome {
    Pending,
    Ready(Option<i64>),
    Cancelled,
}
struct Job {
    deadline: Instant,
    outcome: Mutex<Outcome>,
}
#[derive(Default)]
struct Registry {
    next: i64,
    jobs: BTreeMap<i64, Arc<Job>>,
}
static JOBS: OnceLock<Mutex<Registry>> = OnceLock::new();
fn registry() -> &'static Mutex<Registry> {
    JOBS.get_or_init(|| Mutex::new(Registry::default()))
}
fn cancel(token: i64) {
    if token == 0 {
        return;
    }
    let job = registry()
        .lock()
        .ok()
        .and_then(|mut r| r.jobs.remove(&token));
    if let Some(job) = job {
        if let Ok(mut outcome) = job.outcome.lock() {
            *outcome = Outcome::Cancelled;
        }
    }
}
/// # Safety
/// name is a valid compiler-provided static NUL-terminated UTF-8 basename.
/// The independent private-file runtime checks the operator grant and policy.
#[no_mangle]
pub unsafe extern "C" fn tern_async_fs_int_begin(name: *const c_char, timeout: i64) -> i64 {
    if name.is_null() || !(1..=60000).contains(&timeout) {
        return 0;
    }
    let Ok(name) = unsafe { CStr::from_ptr(name) }.to_str() else {
        return 0;
    };
    if name.len() > 64
        || name.is_empty()
        || !name.as_bytes()[0].is_ascii_alphanumeric()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    {
        return 0;
    }
    let name = name.to_owned();
    start_job(timeout, move || {
        super::fs_read::read_granted(&name)
            .ok()
            .and_then(|s| super::parse_int(&s))
    })
}
fn start_job(timeout: i64, work: impl FnOnce() -> Option<i64> + Send + 'static) -> i64 {
    if !(1..=60000).contains(&timeout) {
        return 0;
    }
    let Some(permit) = Permit::reserve() else {
        return 0;
    };
    let job = Arc::new(Job {
        deadline: Instant::now() + Duration::from_millis(timeout as u64),
        outcome: Mutex::new(Outcome::Pending),
    });
    let Ok(mut r) = registry().lock() else {
        return 0;
    };
    // Bound even completed-but-uncollected jobs. Worker count is independent.
    if r.jobs.len() >= MAX_WORKERS {
        return 0;
    }
    let Some(token) = r.next.checked_add(1) else {
        return 0;
    };
    r.next = token;
    r.jobs.insert(token, job.clone());
    drop(r);
    let worker = std::thread::Builder::new()
        .stack_size(512 * 1024)
        .spawn(move || {
            let _permit = permit;
            let value = work();
            if let Ok(mut outcome) = job.outcome.lock() {
                if matches!(*outcome, Outcome::Pending) {
                    *outcome = Outcome::Ready(value);
                }
            }
        });
    if worker.is_err() {
        cancel(token);
        return 0;
    }
    // Dropping the handle does not join; cancellation never waits on disk.
    drop(worker);
    token
}
/// # Safety
/// out is a valid compiler-provided i64 slot for this call only; never retained.
/// Returns -1 pending, 0 absent, 1 with every signed Int64 preserved in out.
#[no_mangle]
pub unsafe extern "C" fn tern_async_fs_int_poll(token: i64, out: *mut i64) -> i64 {
    if out.is_null() {
        cancel(token);
        return 0;
    }
    unsafe {
        out.write(0);
    }
    let job = registry()
        .lock()
        .ok()
        .and_then(|r| r.jobs.get(&token).cloned());
    let Some(job) = job else {
        return 0;
    };
    if Instant::now() >= job.deadline {
        cancel(token);
        return 0;
    }
    let result = match job.outcome.lock() {
        Ok(mut outcome) => match *outcome {
            Outcome::Pending => return -1,
            Outcome::Ready(value) => {
                *outcome = Outcome::Cancelled;
                value
            }
            Outcome::Cancelled => None,
        },
        Err(_) => None,
    };
    // Deadline wins even if it elapsed while this short lock was acquired.
    cancel(token);
    if Instant::now() >= job.deadline {
        return 0;
    }
    if let Some(value) = result {
        unsafe {
            out.write(value);
        }
        1
    } else {
        0
    }
}
#[no_mangle]
pub extern "C" fn tern_async_fs_int_cancel(token: i64) {
    cancel(token);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancellation_holds_worker_permit_until_actual_completion() {
        use std::sync::Barrier;
        let barrier = Arc::new(Barrier::new(MAX_WORKERS + 1));
        let mut ids = Vec::new();
        for _ in 0..MAX_WORKERS {
            let b = barrier.clone();
            let token = start_job(1000, move || {
                b.wait();
                Some(i64::MAX)
            });
            assert!(token > 0);
            ids.push(token);
        }
        assert_eq!(ACTIVE.load(Ordering::Acquire), MAX_WORKERS);
        for token in ids {
            cancel(token);
            let mut out = 42;
            assert_eq!(unsafe { tern_async_fs_int_poll(token, &mut out) }, 0);
            assert_eq!(out, 0);
        }
        assert!(registry().lock().unwrap().jobs.is_empty());
        assert_eq!(start_job(1000, || Some(1)), 0);
        barrier.wait();
        let deadline = Instant::now() + Duration::from_secs(3);
        while ACTIVE.load(Ordering::Acquire) != 0 {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
        let token = start_job(1000, || Some(i64::MIN));
        assert!(token > 0);
        let mut out = 0;
        loop {
            let status = unsafe { tern_async_fs_int_poll(token, &mut out) };
            if status != -1 {
                assert_eq!(status, 1);
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(out, i64::MIN);
        assert!(registry().lock().unwrap().jobs.is_empty());
        assert_eq!(unsafe { tern_async_fs_int_poll(token, &mut out) }, 0);
    }
}
