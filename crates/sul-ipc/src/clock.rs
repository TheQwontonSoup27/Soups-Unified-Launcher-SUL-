//! The time source a ring stamps slots and heartbeats with.
//!
//! A ring's timestamps are nanoseconds on a monotonic clock. Two processes compare each other's heartbeats, so the real
//! clock for a ring shared between processes must be one both can read the same way (on Windows, `QueryPerformanceCounter`,
//! which is system-wide); that clock needs an operating-system call and lives in the adapter, not here. This crate has
//! [`ProcessClock`] for rings used inside one process and [`ManualClock`] for tests.
//!
//! `0` means "never" in a heartbeat, so a clock must not return it; both clocks here start at 1.

use core::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

pub trait Clock: Send + Sync {
    /// Nanoseconds on a monotonic clock. Never `0`.
    fn now_ns(&self) -> u64;
}

impl<C: Clock + ?Sized> Clock for Arc<C> {
    #[inline]
    fn now_ns(&self) -> u64 {
        (**self).now_ns()
    }
}

impl<C: Clock + ?Sized> Clock for &C {
    #[inline]
    fn now_ns(&self) -> u64 {
        (**self).now_ns()
    }
}

/// Monotonic nanoseconds since this clock was made. Only comparable inside the process that made it.
#[derive(Debug, Clone, Copy)]
pub struct ProcessClock {
    start: Instant,
}

impl ProcessClock {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl Default for ProcessClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for ProcessClock {
    #[inline]
    fn now_ns(&self) -> u64 {
        // +1 so the first reading is not the "never" value; saturates after 584 years.
        u64::try_from(self.start.elapsed().as_nanos())
            .unwrap_or(u64::MAX - 1)
            .saturating_add(1)
    }
}

/// A clock a test moves by hand.
#[derive(Debug)]
pub struct ManualClock(AtomicU64);

impl ManualClock {
    pub fn new(start_ns: u64) -> Self {
        Self(AtomicU64::new(start_ns.max(1)))
    }

    pub fn set(&self, ns: u64) {
        self.0.store(ns.max(1), Ordering::SeqCst);
    }

    pub fn advance(&self, ns: u64) {
        self.0.fetch_add(ns, Ordering::SeqCst);
    }
}

impl Clock for ManualClock {
    #[inline]
    fn now_ns(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_clock_never_returns_zero_and_does_not_go_back() {
        let clock = ProcessClock::new();
        let mut last = 0;
        for _ in 0..1000 {
            let now = clock.now_ns();
            assert!(now >= 1);
            assert!(now >= last);
            last = now;
        }
    }

    #[test]
    fn manual_clock_moves_only_when_told_and_is_never_zero() {
        let clock = ManualClock::new(0);
        assert_eq!(clock.now_ns(), 1);
        clock.advance(10);
        assert_eq!(clock.now_ns(), 11);
        clock.set(0);
        assert_eq!(clock.now_ns(), 1);
        clock.set(500);
        assert_eq!(Arc::new(clock).now_ns(), 500);
    }
}
