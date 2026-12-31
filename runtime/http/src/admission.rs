//! Optional operator limits on authenticated, framed requests and synchronous work.
use std::{cell::Cell, ffi::OsStr, time::Instant};
const UNIT: u128 = 1_000_000_000;

fn canonical(value: &OsStr, max: u64) -> Option<u64> {
    let s = value.to_str()?;
    if s.is_empty() || s.starts_with('0') || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n = s.parse::<u64>().ok()?;
    (n <= max).then_some(n)
}

fn setting(name: &'static str, max: u64) -> Result<Option<u64>, &'static str> {
    std::env::var_os(name)
        .map(|v| canonical(&v, max).ok_or(name))
        .transpose()
}

pub(super) struct Rate {
    per_second: u64,
    capacity: u128,
    credit: u128,
    last: Instant,
}
impl Rate {
    fn new(rate: u64, burst: u64, now: Instant) -> Self {
        let capacity = u128::from(burst) * UNIT;
        Self {
            per_second: rate,
            capacity,
            credit: capacity,
            last: now,
        }
    }
    pub(super) fn allow(&mut self, now: Instant) -> bool {
        let elapsed = now.saturating_duration_since(self.last).as_nanos();
        self.last = self.last.max(now);
        self.credit = self
            .credit
            .saturating_add(elapsed.saturating_mul(u128::from(self.per_second)))
            .min(self.capacity);
        if self.credit < UNIT {
            return false;
        }
        self.credit -= UNIT;
        true
    }
}
pub(super) fn configuration() -> Result<(Option<Rate>, Option<u64>), &'static str> {
    let rate = setting("TERN_HTTP_RATE_PER_SEC", 10_000)?;
    let burst = setting("TERN_HTTP_RATE_BURST", 10_000)?;
    let fuel = setting("TERN_HTTP_HANDLER_FUEL", 10_000_000)?;
    if rate.is_none() && burst.is_some() {
        return Err("TERN_HTTP_RATE_BURST requires TERN_HTTP_RATE_PER_SEC");
    }
    Ok((
        rate.map(|r| Rate::new(r, burst.unwrap_or(r), Instant::now())),
        fuel,
    ))
}

pub(super) fn user_configuration(count: usize) -> Result<Vec<Rate>, &'static str> {
    let rate = setting("TERN_HTTP_USER_RATE_PER_SEC", 10_000)?;
    let burst = setting("TERN_HTTP_USER_RATE_BURST", 10_000)?;
    if burst.is_some() && rate.is_none() {
        return Err("TERN_HTTP_USER_RATE_BURST requires TERN_HTTP_USER_RATE_PER_SEC");
    }
    let rate = rate.unwrap_or(20);
    let burst = burst.unwrap_or(rate);
    let now = Instant::now();
    Ok((0..count).map(|_| Rate::new(rate, burst, now)).collect())
}

thread_local! {
    static FUEL: Cell<Option<u64>> = const { Cell::new(None) };
}
pub(super) struct FuelScope(Option<u64>);
impl FuelScope {
    pub(super) fn enter(fuel: Option<u64>) -> Self {
        Self(FUEL.with(|f| f.replace(fuel)))
    }
}
impl Drop for FuelScope {
    fn drop(&mut self) {
        FUEL.with(|f| f.set(self.0));
    }
}

/// Compiler-inserted deterministic function/loop/statement work unit.
/// No-op outside synchronous HTTP dispatch or when the operator limit is unset.
#[no_mangle]
pub extern "C" fn tern_http_charge() {
    FUEL.with(|f| {
        if let Some(n) = f.get() {
            if n == 0 {
                eprintln!("TERN-R0105: HTTP handler work budget exhausted");
                std::process::exit(76);
            }
            f.set(Some(n - 1));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn canonical_limits() {
        for s in [
            "",
            "0",
            "01",
            "-1",
            "+1",
            " 1",
            "1 ",
            "１",
            "10001",
            "999999999999999999999999",
        ] {
            assert_eq!(canonical(OsStr::new(s), 10_000), None);
        }
        assert_eq!(canonical(OsStr::new("1"), 10_000), Some(1));
        assert_eq!(canonical(OsStr::new("10000"), 10_000), Some(10_000));
    }
    #[test]
    fn exact_fractional_refill_and_cap() {
        let now = Instant::now();
        let mut r = Rate::new(2, 3, now);
        for _ in 0..3 {
            assert!(r.allow(now));
        }
        assert!(!r.allow(now));
        assert!(!r.allow(now + Duration::from_nanos(499_999_999)));
        assert!(r.allow(now + Duration::from_millis(500)));
        assert!(!r.allow(now + Duration::from_millis(500)));
        let later = now + Duration::from_secs(100);
        for _ in 0..3 {
            assert!(r.allow(later));
        }
        assert!(!r.allow(later));
    }
    #[test]
    fn scoped_fuel_restoration() {
        tern_http_charge();
        let _guard = FuelScope::enter(Some(2));
        tern_http_charge();
        assert_eq!(FUEL.with(Cell::get), Some(1));
        {
            let _nested = FuelScope::enter(Some(3));
            tern_http_charge();
            assert_eq!(FUEL.with(Cell::get), Some(2));
        }
        assert_eq!(FUEL.with(Cell::get), Some(1));
        tern_http_charge();
        assert_eq!(FUEL.with(Cell::get), Some(0));
    }
}
