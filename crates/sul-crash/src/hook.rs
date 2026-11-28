//! The panic hook: connects `std::panic` to the [`CrashHandler`] (Ch. 12 §2.3, "std::panic hooks").
//!
//! The hook runs on the panicking thread, at the moment of the panic, before anything unwinds. It does three things in this
//! order: hands the panic to the handler (record, dump, rotate, count), keeps what was decided where the same thread can
//! pick it up ([`supervised`]), and, if asked, calls the hook that was there before.
//!
//! **No re-entrancy guard, on purpose.** A panic inside a panic hook aborts the process (the standard library sees it and
//! does not unwind, so no guard of ours could catch it). The protection is that nothing the handler calls is allowed to
//! panic: the sanitiser is tested on hostile input, the file operations return errors, the locks are taken through
//! `PoisonError::into_inner`, and the thread-local below is touched only through its fallible accessors. A [`CrashSink`]
//! or an `on_handled` callback that panics is a bug in that implementation, and it costs the process.
//!
//! **The previous hook is not called by default.** The standard hook prints the raw message, with whatever path or name it
//! holds, to standard error; the crash log has the redacted one. [`Hook::chain_previous`] turns the old behaviour back on
//! (a developer's console, a test run).
//!
//! The hook is process-wide and is installed once per process; there is no uninstall.

use crate::handler::{CrashHandler, Handled, PanicReport};
use std::cell::RefCell;
use std::panic::{self, AssertUnwindSafe, UnwindSafe};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The name a panic is counted under when its thread has none.
pub const UNNAMED_THREAD: &str = "(unnamed)";

/// Called after each panic has been handled, on the panicking thread. It must be quick and must not panic.
pub type OnHandled = Box<dyn Fn(&str, &Handled) + Send + Sync>;

/// Why a hook could not be installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallError {
    /// A hook of this crate is already installed in this process.
    AlreadyInstalled,
}

static INSTALLED: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// What the hook decided about the last panic on this thread, for [`supervised`] to collect.
    static LAST: RefCell<Option<Handled>> = const { RefCell::new(None) };
}

/// Builds and installs the hook.
pub struct Hook {
    handler: Arc<CrashHandler>,
    chain_previous: bool,
    on_handled: Option<OnHandled>,
}

impl Hook {
    pub fn new(handler: Arc<CrashHandler>) -> Self {
        Self {
            handler,
            chain_previous: false,
            on_handled: None,
        }
    }

    /// Also call the hook that was installed before this one (by default it is replaced).
    pub fn chain_previous(mut self, yes: bool) -> Self {
        self.chain_previous = yes;
        self
    }

    /// Be told about every handled panic, with the subsystem it was counted against.
    pub fn on_handled(mut self, callback: OnHandled) -> Self {
        self.on_handled = Some(callback);
        self
    }

    /// Install it for the rest of the process.
    pub fn install(self) -> Result<(), InstallError> {
        if INSTALLED
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(InstallError::AlreadyInstalled);
        }
        let Self {
            handler,
            chain_previous,
            on_handled,
        } = self;
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            let report = PanicReport::from_hook(info);
            let subsystem = report
                .thread
                .clone()
                .unwrap_or_else(|| UNNAMED_THREAD.to_owned());
            let handled = handler.handle(&subsystem, &report);
            if let Some(callback) = &on_handled {
                callback(&subsystem, &handled);
            }
            // `try_with` and `try_borrow_mut`: a panic while a thread is being torn down must not become a second panic.
            let _ = LAST.try_with(|last| {
                if let Ok(mut slot) = last.try_borrow_mut() {
                    *slot = Some(handled);
                }
            });
            if chain_previous {
                previous(info);
            }
        }));
        Ok(())
    }
}

/// A supervised call that panicked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caught {
    /// What the hook decided, or `None` if no hook of this crate was installed (nothing was recorded or dumped, and there
    /// is no verdict: the caller must treat the panic as a first one and say so).
    pub handled: Option<Handled>,
}

/// Run `f` and catch a panic in it at this boundary: the `catch_unwind` of Ch. 12 §2.3 for a supervised thread in `sul.exe`.
///
/// The hook has already recorded and dumped the panic by the time this returns `Err`; `Caught::handled` carries its verdict
/// (respawn, or degraded after the third). Respawning, after validating shared state against the last-known-good copy, is
/// the caller's.
///
/// With `panic = "abort"` (the `release-small` profile) nothing unwinds and this never returns `Err`: the hook still runs,
/// then the process ends, and the parent restarts it.
pub fn supervised<R>(f: impl FnOnce() -> R + UnwindSafe) -> Result<R, Caught> {
    let _ = LAST.try_with(|last| {
        if let Ok(mut slot) = last.try_borrow_mut() {
            *slot = None;
        }
    });
    match panic::catch_unwind(AssertUnwindSafe(f)) {
        Ok(value) => Ok(value),
        Err(_) => {
            let handled = LAST
                .try_with(|last| last.try_borrow_mut().ok().and_then(|mut slot| slot.take()))
                .ok()
                .flatten();
            Err(Caught { handled })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_panic_the_value_comes_back() {
        assert_eq!(supervised(|| 7).unwrap(), 7);
    }

    #[test]
    fn a_panic_without_the_hook_is_caught_and_says_nothing_was_handled() {
        // The hook is process-wide and is not installed in the unit-test binary (tests/panic_hook.rs does that, in a
        // process of its own), so the panic is caught and there is no verdict.
        let caught = supervised(|| -> u32 { panic!("not handled") });
        assert_eq!(caught.unwrap_err(), Caught { handled: None });
    }
}
