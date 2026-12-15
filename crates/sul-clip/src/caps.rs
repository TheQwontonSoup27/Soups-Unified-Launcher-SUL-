//! How many clips may be made, how close together, and how much drive they may take.
//!
//! In plain words: whoever asks for a clip (the owner's hotkey, a game event, J.A.R.V.I.S.), this gate decides whether one
//! more clip is allowed right now. It is the same gate for everyone, and it lives in SUL's code, so an AI cannot talk its way
//! past it. A refusal says why and how long to wait, in words a person can read.
//!
//! The gate is given the time in milliseconds on every call and keeps no clock of its own. It counts a clip when it is
//! admitted, forgets it when it is an hour old, and counts bytes against a quota until a clip is released (deleted).

use std::collections::VecDeque;
use thiserror::Error;

/// One hour in milliseconds: the window the hourly cap counts over.
pub const HOUR_MS: u64 = 3_600_000;

/// The three limits. Built with [`ClipCaps::new`], which refuses a limit that would make every clip impossible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipCaps {
    max_per_hour: u32,
    min_gap_ms: u64,
    disk_quota_bytes: u64,
}

/// Why a set of limits was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CapsError {
    /// The hourly cap was 0.
    #[error("the most clips per hour must be at least 1")]
    NoClipsAllowed,
    /// The quota was 0 bytes.
    #[error("the clip folder's quota must be more than 0 bytes")]
    NoRoom,
}

impl ClipCaps {
    /// The limits: at most `max_per_hour` clips in any hour, at least `min_gap_ms` between two clips (0 means no gap is
    /// required), and at most `disk_quota_bytes` in all the clips together.
    pub fn new(
        max_per_hour: u32,
        min_gap_ms: u64,
        disk_quota_bytes: u64,
    ) -> Result<Self, CapsError> {
        if max_per_hour == 0 {
            return Err(CapsError::NoClipsAllowed);
        }
        if disk_quota_bytes == 0 {
            return Err(CapsError::NoRoom);
        }
        Ok(Self {
            max_per_hour,
            min_gap_ms,
            disk_quota_bytes,
        })
    }

    /// The most clips in any hour.
    pub const fn max_per_hour(&self) -> u32 {
        self.max_per_hour
    }

    /// The least time between two clips, in milliseconds.
    pub const fn min_gap_ms(&self) -> u64 {
        self.min_gap_ms
    }

    /// The most bytes all the clips may take together.
    pub const fn disk_quota_bytes(&self) -> u64 {
        self.disk_quota_bytes
    }
}

/// Why one more clip is not allowed right now. Every variant means "do not make the clip"; none of them is an error in SUL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The time given is earlier than the last clip's. Nothing is made until the clock catches up, because a clock that
    /// went backwards would let the hourly cap be dodged.
    #[error(
        "the clock went backwards ({last_ms} ms, then {now_ms} ms), so no clip is made until it catches up"
    )]
    ClockWentBackwards {
        /// The time of the last admitted clip.
        last_ms: u64,
        /// The earlier time that was just given.
        now_ms: u64,
    },
    /// The last clip was too recent.
    #[error("too soon after the last clip: wait {wait_ms} ms")]
    TooSoon {
        /// How long until another clip is allowed.
        wait_ms: u64,
    },
    /// The hourly cap is used up.
    #[error("the hourly cap of {cap} clips is reached: try again in {retry_after_ms} ms")]
    HourlyCapReached {
        /// The cap.
        cap: u32,
        /// How long until the oldest clip in the hour ages out and frees a place.
        retry_after_ms: u64,
    },
    /// The clip would take the folder past its quota.
    #[error("the clip folder would pass its quota by {over_by} bytes")]
    QuotaExceeded {
        /// How many bytes over.
        over_by: u64,
    },
}

/// The gate. One per clip folder.
#[derive(Debug, Clone)]
pub struct CapGate {
    caps: ClipCaps,
    /// The times of the clips admitted in the last hour, oldest first.
    admitted: VecDeque<u64>,
    used_bytes: u64,
}

impl CapGate {
    /// A gate with `used_bytes` already in the folder (so a restart does not forget what is there).
    pub fn new(caps: ClipCaps, used_bytes: u64) -> Self {
        Self {
            caps,
            admitted: VecDeque::new(),
            used_bytes,
        }
    }

    /// Asks to make one clip of `size_bytes` at `now_ms`. On `Ok` the clip is counted; on `Err` nothing is counted and the
    /// reason says what to wait for. The checks run in this order: the clock, the gap, the hourly cap, the quota.
    pub fn admit(&mut self, now_ms: u64, size_bytes: u64) -> Result<(), Refusal> {
        if let Some(&last_ms) = self.admitted.back().filter(|&&last_ms| now_ms < last_ms) {
            return Err(Refusal::ClockWentBackwards { last_ms, now_ms });
        }
        // Forget the clips that are a full hour old or older. `now_ms` is not before any of them, so this cannot underflow.
        while self
            .admitted
            .front()
            .is_some_and(|&t| now_ms - t >= HOUR_MS)
        {
            self.admitted.pop_front();
        }
        if let Some(&last_ms) = self.admitted.back() {
            let since = now_ms - last_ms;
            if since < self.caps.min_gap_ms {
                return Err(Refusal::TooSoon {
                    wait_ms: self.caps.min_gap_ms - since,
                });
            }
        }
        if self.admitted.len() as u64 >= u64::from(self.caps.max_per_hour) {
            // The oldest clip in the window is the first to age out. It is there, because the window is not empty.
            let oldest = self.admitted.front().copied().unwrap_or(now_ms);
            return Err(Refusal::HourlyCapReached {
                cap: self.caps.max_per_hour,
                retry_after_ms: (oldest + HOUR_MS) - now_ms,
            });
        }
        match self.used_bytes.checked_add(size_bytes) {
            Some(total) if total <= self.caps.disk_quota_bytes => {
                self.used_bytes = total;
                self.admitted.push_back(now_ms);
                Ok(())
            }
            Some(total) => Err(Refusal::QuotaExceeded {
                over_by: total - self.caps.disk_quota_bytes,
            }),
            None => Err(Refusal::QuotaExceeded { over_by: u64::MAX }),
        }
    }

    /// A clip of `bytes` was deleted: its room is free again. Frees at most what was counted.
    pub fn release(&mut self, bytes: u64) {
        self.used_bytes = self.used_bytes.saturating_sub(bytes);
    }

    /// The bytes counted against the quota now.
    pub const fn used_bytes(&self) -> u64 {
        self.used_bytes
    }

    /// The clips counted in the hour that ends at `now_ms`.
    pub fn clips_in_the_last_hour(&self, now_ms: u64) -> usize {
        self.admitted
            .iter()
            .filter(|&&t| now_ms.saturating_sub(t) < HOUR_MS)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gate(max: u32, gap: u64, quota: u64) -> CapGate {
        CapGate::new(ClipCaps::new(max, gap, quota).unwrap(), 0)
    }

    #[test]
    fn limits_that_make_every_clip_impossible_are_refused() {
        assert_eq!(ClipCaps::new(0, 0, 10), Err(CapsError::NoClipsAllowed));
        assert_eq!(ClipCaps::new(1, 0, 0), Err(CapsError::NoRoom));
        let caps = ClipCaps::new(3, 500, 99).unwrap();
        assert_eq!(
            (
                caps.max_per_hour(),
                caps.min_gap_ms(),
                caps.disk_quota_bytes()
            ),
            (3, 500, 99)
        );
    }

    #[test]
    fn the_first_clip_is_allowed() {
        assert_eq!(gate(2, 1_000, 100).admit(0, 10), Ok(()));
    }

    #[test]
    fn two_clips_closer_than_the_gap_are_refused_with_the_wait() {
        let mut g = gate(10, 1_000, 1_000);
        g.admit(5_000, 1).unwrap();
        assert_eq!(g.admit(5_400, 1), Err(Refusal::TooSoon { wait_ms: 600 }));
    }

    #[test]
    fn a_clip_exactly_one_gap_later_is_allowed() {
        let mut g = gate(10, 1_000, 1_000);
        g.admit(5_000, 1).unwrap();
        assert_eq!(g.admit(6_000, 1), Ok(()));
        assert_eq!(g.admit(6_999, 1), Err(Refusal::TooSoon { wait_ms: 1 }));
    }

    #[test]
    fn a_gap_of_zero_asks_for_no_waiting() {
        let mut g = gate(10, 0, 1_000);
        g.admit(100, 1).unwrap();
        assert_eq!(g.admit(100, 1), Ok(()));
    }

    #[test]
    fn the_hourly_cap_refuses_and_says_when_a_place_frees() {
        let mut g = gate(2, 0, 1_000);
        g.admit(1_000, 1).unwrap();
        g.admit(2_000, 1).unwrap();
        // The clip at 1,000 ages out at 1,000 + one hour.
        assert_eq!(
            g.admit(10_000, 1),
            Err(Refusal::HourlyCapReached {
                cap: 2,
                retry_after_ms: 1_000 + HOUR_MS - 10_000
            })
        );
    }

    #[test]
    fn the_hour_slides_and_a_place_frees_exactly_when_the_oldest_clip_is_an_hour_old() {
        let mut g = gate(2, 0, 1_000);
        g.admit(1_000, 1).unwrap();
        g.admit(2_000, 1).unwrap();
        assert!(g.admit(1_000 + HOUR_MS - 1, 1).is_err());
        assert_eq!(g.admit(1_000 + HOUR_MS, 1), Ok(()));
        // The clip at 2,000 is still inside the hour, so the cap is full again.
        assert!(g.admit(1_000 + HOUR_MS + 1, 1).is_err());
    }

    #[test]
    fn a_clip_at_time_zero_still_counts_near_the_start() {
        let mut g = gate(1, 0, 1_000);
        g.admit(0, 1).unwrap();
        assert!(matches!(
            g.admit(100, 1),
            Err(Refusal::HourlyCapReached { .. })
        ));
    }

    #[test]
    fn a_clock_that_goes_backwards_is_refused() {
        let mut g = gate(10, 0, 1_000);
        g.admit(9_000, 1).unwrap();
        assert_eq!(
            g.admit(8_999, 1),
            Err(Refusal::ClockWentBackwards {
                last_ms: 9_000,
                now_ms: 8_999
            })
        );
        assert_eq!(g.admit(9_000, 1), Ok(()));
    }

    #[test]
    fn the_quota_allows_an_exact_fit_and_refuses_one_byte_more() {
        let mut g = gate(10, 0, 100);
        assert_eq!(g.admit(0, 100), Ok(()));
        assert_eq!(g.admit(1, 1), Err(Refusal::QuotaExceeded { over_by: 1 }));
        let mut h = gate(10, 0, 100);
        assert_eq!(h.admit(0, 101), Err(Refusal::QuotaExceeded { over_by: 1 }));
    }

    #[test]
    fn bytes_already_in_the_folder_count_against_the_quota() {
        let mut g = CapGate::new(ClipCaps::new(10, 0, 100).unwrap(), 90);
        assert_eq!(g.admit(0, 11), Err(Refusal::QuotaExceeded { over_by: 1 }));
        assert_eq!(g.admit(0, 10), Ok(()));
        assert_eq!(g.used_bytes(), 100);
    }

    #[test]
    fn releasing_a_clip_frees_its_room_and_never_more_than_was_counted() {
        let mut g = gate(10, 0, 100);
        g.admit(0, 60).unwrap();
        g.release(60);
        assert_eq!(g.used_bytes(), 0);
        g.release(500);
        assert_eq!(g.used_bytes(), 0);
        assert_eq!(g.admit(1, 100), Ok(()));
    }

    #[test]
    fn a_refused_clip_changes_nothing() {
        let mut g = gate(1, 1_000, 100);
        g.admit(0, 10).unwrap();
        let before = (g.used_bytes(), g.clips_in_the_last_hour(10));
        assert!(g.admit(10, 10).is_err()); // too soon
        assert!(g.admit(2_000, 10).is_err()); // hourly cap
        let mut q = gate(5, 0, 10);
        assert!(q.admit(0, 11).is_err()); // quota
        assert_eq!((g.used_bytes(), g.clips_in_the_last_hour(10)), before);
        assert_eq!((q.used_bytes(), q.clips_in_the_last_hour(0)), (0, 0));
    }

    #[test]
    fn a_size_that_overflows_is_a_quota_refusal_not_a_panic() {
        let mut g = CapGate::new(ClipCaps::new(1, 0, u64::MAX).unwrap(), u64::MAX);
        assert_eq!(
            g.admit(0, 1),
            Err(Refusal::QuotaExceeded { over_by: u64::MAX })
        );
    }

    #[test]
    fn the_checks_run_in_the_stated_order() {
        // Too soon, over the hourly cap and over the quota at once: the gap is reported first.
        let mut g = gate(1, 1_000, 5);
        g.admit(0, 5).unwrap();
        assert!(matches!(g.admit(10, 100), Err(Refusal::TooSoon { .. })));
        // Past the gap but over the cap and the quota: the cap is reported before the quota.
        assert!(matches!(
            g.admit(2_000, 100),
            Err(Refusal::HourlyCapReached { .. })
        ));
    }

    #[test]
    fn every_refusal_reads_as_a_sentence() {
        let all = [
            Refusal::ClockWentBackwards {
                last_ms: 2,
                now_ms: 1,
            },
            Refusal::TooSoon { wait_ms: 5 },
            Refusal::HourlyCapReached {
                cap: 3,
                retry_after_ms: 9,
            },
            Refusal::QuotaExceeded { over_by: 4 },
        ];
        for refusal in all {
            let text = refusal.to_string();
            assert!(text.len() > 20 && !text.contains('{'), "{text}");
        }
    }
}
