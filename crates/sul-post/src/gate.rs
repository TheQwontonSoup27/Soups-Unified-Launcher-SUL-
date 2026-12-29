//! When a post may be sent, from what Discord answered last time. Pure: the caller supplies the clock (milliseconds).

use crate::post::Job;
use std::collections::{HashMap, VecDeque};

/// A wait Discord asks for is honoured, but never more than an hour.
pub const MAX_WAIT_MS: u64 = 3_600_000;
/// Three failures in a row pause a channel (not the emergency one) for ten minutes.
pub const FAILS_BEFORE_PAUSE: u8 = 3;
pub const PAUSE_MS: u64 = 600_000;
/// At most 50 refused requests (401, 403, 429) in an hour, far under Discord's own limit; then all but the emergency channel stop.
pub const INVALID_BUDGET: usize = 50;
pub const INVALID_WINDOW_MS: u64 = 3_600_000;

/// What Discord answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Sent,
    /// 429. `shared` is true for Discord's shared-scope limits, which do not count against us.
    RateLimited {
        retry_after_ms: u64,
        shared: bool,
    },
    /// 404 or 401: the webhook was deleted or its token is wrong. Never tried again.
    Gone,
    /// 403.
    Refused,
    /// 413: the file was too big. A problem with the file, not with the channel.
    TooBig,
    /// Anything else: 5xx, timeout, no connection.
    Failed,
}

/// Why a post must wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// The webhook is gone: ask the owner for a new address.
    Dead,
    /// Not before this time.
    Until(u64),
    /// Too many refused requests: everything but the emergency channel stops for a while.
    Paused,
}

#[derive(Default)]
struct Chan {
    dead: bool,
    blocked_until: u64,
    fails: u8,
}

#[derive(Default)]
pub struct Gate {
    chans: HashMap<Job, Chan>,
    invalid: VecDeque<u64>,
}

impl Gate {
    pub fn new() -> Self {
        Self::default()
    }

    fn prune(&mut self, now_ms: u64) {
        while let Some(&t) = self.invalid.front() {
            if now_ms.saturating_sub(t) >= INVALID_WINDOW_MS {
                self.invalid.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn may_send(&mut self, job: Job, now_ms: u64) -> Result<(), Wait> {
        self.prune(now_ms);
        let c = self.chans.entry(job).or_default();
        if c.dead {
            return Err(Wait::Dead);
        }
        if now_ms < c.blocked_until {
            return Err(Wait::Until(c.blocked_until));
        }
        if job != Job::Emergency && self.invalid.len() >= INVALID_BUDGET {
            return Err(Wait::Paused);
        }
        Ok(())
    }

    pub fn record(&mut self, job: Job, now_ms: u64, reply: Reply) {
        let mut counts_invalid = false;
        let c = self.chans.entry(job).or_default();
        match reply {
            Reply::Sent => c.fails = 0,
            Reply::RateLimited {
                retry_after_ms,
                shared,
            } => {
                c.blocked_until = now_ms.saturating_add(retry_after_ms.min(MAX_WAIT_MS));
                counts_invalid = !shared;
            }
            Reply::Gone => {
                c.dead = true;
                counts_invalid = true;
            }
            Reply::Refused => {
                counts_invalid = true;
                bump(c, job, now_ms);
            }
            Reply::TooBig => {}
            Reply::Failed => bump(c, job, now_ms),
        }
        if counts_invalid {
            self.invalid.push_back(now_ms);
        }
    }

    /// The owner pasted a new address: the channel starts clean.
    pub fn address_replaced(&mut self, job: Job) {
        self.chans.insert(job, Chan::default());
    }
}

fn bump(c: &mut Chan, job: Job, now_ms: u64) {
    c.fails = c.fails.saturating_add(1);
    if job != Job::Emergency && c.fails >= FAILS_BEFORE_PAUSE {
        c.blocked_until = now_ms.saturating_add(PAUSE_MS);
        c.fails = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RL: fn(u64, bool) -> Reply = |ms, shared| Reply::RateLimited {
        retry_after_ms: ms,
        shared,
    };

    #[test]
    fn a_fresh_gate_lets_every_job_send() {
        let mut g = Gate::new();
        for j in Job::ALL {
            assert_eq!(g.may_send(j, 0), Ok(()));
        }
    }

    #[test]
    fn a_rate_limit_blocks_only_that_job_until_the_time_it_names() {
        let mut g = Gate::new();
        g.record(Job::Clips, 1000, RL(2500, false));
        assert_eq!(g.may_send(Job::Clips, 1000), Err(Wait::Until(3500)));
        assert_eq!(g.may_send(Job::Clips, 3499), Err(Wait::Until(3500)));
        assert_eq!(g.may_send(Job::Clips, 3500), Ok(()));
        assert_eq!(g.may_send(Job::Recaps, 1000), Ok(()));
    }

    #[test]
    fn a_wait_longer_than_an_hour_is_cut_to_an_hour() {
        let mut g = Gate::new();
        g.record(Job::Alerts, 0, RL(u64::MAX, true));
        assert_eq!(g.may_send(Job::Alerts, 1), Err(Wait::Until(3_600_000)));
    }

    #[test]
    fn a_deleted_webhook_is_never_tried_again_until_the_address_is_replaced() {
        let mut g = Gate::new();
        g.record(Job::Alerts, 5, Reply::Gone);
        assert_eq!(g.may_send(Job::Alerts, 10_000_000_000), Err(Wait::Dead));
        assert_eq!(g.may_send(Job::Clips, 6), Ok(()));
        g.address_replaced(Job::Alerts);
        assert_eq!(g.may_send(Job::Alerts, 7), Ok(()));
    }

    #[test]
    fn three_failures_in_a_row_pause_the_channel_for_ten_minutes() {
        let mut g = Gate::new();
        g.record(Job::Recaps, 0, Reply::Failed);
        g.record(Job::Recaps, 1, Reply::Failed);
        assert_eq!(g.may_send(Job::Recaps, 2), Ok(()));
        g.record(Job::Recaps, 2, Reply::Failed);
        assert_eq!(g.may_send(Job::Recaps, 3), Err(Wait::Until(600_002)));
        assert_eq!(g.may_send(Job::Recaps, 600_002), Ok(()));
    }

    #[test]
    fn a_success_resets_the_count_of_failures() {
        let mut g = Gate::new();
        g.record(Job::Recaps, 0, Reply::Failed);
        g.record(Job::Recaps, 1, Reply::Failed);
        g.record(Job::Recaps, 2, Reply::Sent);
        g.record(Job::Recaps, 3, Reply::Failed);
        g.record(Job::Recaps, 4, Reply::Failed);
        assert_eq!(g.may_send(Job::Recaps, 5), Ok(()));
    }

    #[test]
    fn a_refusal_counts_as_a_failure_and_a_too_big_file_does_not() {
        let mut g = Gate::new();
        for t in 0..3 {
            g.record(Job::Clips, t, Reply::TooBig);
        }
        assert_eq!(g.may_send(Job::Clips, 3), Ok(()));
        for t in 0..3 {
            g.record(Job::Clips, t, Reply::Refused);
        }
        assert!(g.may_send(Job::Clips, 3).is_err());
    }

    #[test]
    fn the_emergency_channel_is_never_paused_by_failures() {
        let mut g = Gate::new();
        for t in 0..10 {
            g.record(Job::Emergency, t, Reply::Failed);
        }
        assert_eq!(g.may_send(Job::Emergency, 10), Ok(()));
    }

    #[test]
    fn the_emergency_channel_still_waits_for_a_rate_limit_and_stops_when_gone() {
        let mut g = Gate::new();
        g.record(Job::Emergency, 0, RL(1000, false));
        assert_eq!(g.may_send(Job::Emergency, 10), Err(Wait::Until(1000)));
        g.record(Job::Emergency, 2000, Reply::Gone);
        assert_eq!(g.may_send(Job::Emergency, 3000), Err(Wait::Dead));
    }

    #[test]
    fn fifty_refused_requests_in_an_hour_stop_everything_but_the_emergency_channel() {
        let mut g = Gate::new();
        for t in 0..49 {
            g.record(Job::Clips, t, RL(0, false));
        }
        assert_eq!(g.may_send(Job::Recaps, 100), Ok(()));
        g.record(Job::Clips, 60, RL(0, false));
        assert_eq!(g.may_send(Job::Recaps, 100), Err(Wait::Paused));
        assert_eq!(g.may_send(Job::Alerts, 100), Err(Wait::Paused));
        assert_eq!(g.may_send(Job::Emergency, 100), Ok(()));
    }

    #[test]
    fn the_budget_forgets_refusals_older_than_an_hour() {
        let mut g = Gate::new();
        for _ in 0..50 {
            g.record(Job::Clips, 0, RL(0, false));
        }
        assert_eq!(g.may_send(Job::Recaps, 3_599_999), Err(Wait::Paused));
        assert_eq!(g.may_send(Job::Recaps, 3_600_000), Ok(()));
    }

    #[test]
    fn after_a_pause_three_more_failures_are_needed_for_the_next_one() {
        let mut g = Gate::new();
        for t in 0..3 {
            g.record(Job::Recaps, t, Reply::Failed);
        }
        let later = 700_000;
        g.record(Job::Recaps, later, Reply::Failed);
        assert_eq!(g.may_send(Job::Recaps, later + 1), Ok(()));
        g.record(Job::Recaps, later + 1, Reply::Failed);
        g.record(Job::Recaps, later + 2, Reply::Failed);
        assert!(g.may_send(Job::Recaps, later + 3).is_err());
    }

    #[test]
    fn shared_rate_limits_do_not_count_against_the_budget() {
        let mut g = Gate::new();
        for t in 0..200 {
            g.record(Job::Clips, t, RL(0, true));
        }
        assert_eq!(g.may_send(Job::Recaps, 300), Ok(()));
    }

    #[test]
    fn a_gone_webhook_counts_toward_the_budget() {
        let mut g = Gate::new();
        for _ in 0..50 {
            g.record(Job::Clips, 0, Reply::Gone);
        }
        assert_eq!(g.may_send(Job::Recaps, 1), Err(Wait::Paused));
    }
}
