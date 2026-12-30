//! The clocks of this PC (Windows only).
//!
//! A game does not go on while the PC sleeps, so its hours need a clock that stands still then.

use std::ffi::c_void;
use std::ptr::{from_mut, null};
use std::time::Duration;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryUnbiasedInterruptTime(steps: *mut u64) -> i32;
    fn GetTickCount64() -> u64;
    fn FileTimeToLocalFileTime(utc: *const u64, local: *mut u64) -> i32;
}

#[link(name = "powrprof")]
unsafe extern "system" {
    fn CallNtPowerInformation(
        what: i32,
        input: *const c_void,
        input_size: u32,
        output: *mut c_void,
        output_size: u32,
    ) -> i32;
}

/// Asks when the PC last woke up, counted from its start. Zero when it has not slept.
const LAST_WAKE_TIME: i32 = 14;

/// Since the PC was started, without the time it slept.
pub fn awake() -> Duration {
    let mut passed = 0;
    // SAFETY: `passed` outlives the call.
    unsafe { QueryUnbiasedInterruptTime(&mut passed) };
    steps(passed)
}

/// Since the PC last woke up, or since its start when it has not slept. Zero when Windows does not say.
pub fn since_it_woke_up() -> Duration {
    let mut woke = 0u64;
    let size = size_of_val(&woke) as u32;
    // SAFETY: this question has to come without input; `woke` has room for `size` bytes and outlives the call.
    let failed = unsafe {
        CallNtPowerInformation(LAST_WAKE_TIME, null(), 0, from_mut(&mut woke).cast(), size)
    };
    if failed != 0 {
        return Duration::ZERO;
    }
    // SAFETY: takes nothing and has no preconditions. It goes on while the PC sleeps, as the time of the last wake-up does.
    let now = Duration::from_millis(unsafe { GetTickCount64() });
    now.saturating_sub(steps(woke))
}

/// How far the clock on the owner's wall is ahead of UTC now.
pub fn minutes_ahead_of_utc() -> i32 {
    // Any time will do, because Windows adds what is right today. This one is long enough after its first year.
    let utc = 10 * MINUTE * 60 * 24;
    let mut local = utc;
    // SAFETY: both outlive the call.
    unsafe { FileTimeToLocalFileTime(&utc, &mut local) };
    let ahead = local.cast_signed() - utc.cast_signed();
    i32::try_from(ahead / MINUTE.cast_signed()).unwrap_or(0)
}

/// In the steps of 100 nanoseconds in which Windows counts here.
const MINUTE: u64 = 60 * 10_000_000;

fn steps(steps: u64) -> Duration {
    Duration::from_micros(steps / 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_awake_goes_on() {
        let before = awake();
        std::thread::sleep(Duration::from_millis(50));
        let passed = awake() - before;
        let expected = Duration::from_millis(30)..Duration::from_secs(20);
        assert!(expected.contains(&passed), "{passed:?}");
    }

    #[test]
    fn the_clock_on_the_wall_is_the_one_that_windows_shows() {
        // Asked in another way: PowerShell says it like "-300".
        let asked = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "[DateTimeOffset]::Now.Offset.TotalMinutes",
            ])
            .output()
            .unwrap();
        let expected = String::from_utf8(asked.stdout).unwrap();
        assert_eq!(minutes_ahead_of_utc().to_string(), expected.trim());
    }

    #[test]
    fn since_it_woke_up_it_did_not_sleep() {
        let (since, awake) = (since_it_woke_up(), awake());
        assert!(since > Duration::ZERO);
        // The two clocks do not tick at the same moment.
        assert!(
            since < awake + Duration::from_secs(1),
            "{since:?}, {awake:?}"
        );
    }
}
