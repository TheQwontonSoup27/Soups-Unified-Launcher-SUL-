//! Is the channel alive, and what to do when it is not: the part of `sul-ipc.exe`'s job that needs no process.
//!
//! * [`health`] reads a ring's header and counters without touching either end (it never claims a role and never writes), so
//!   a watchdog or `sul-ipc dump` can call it at any time from any process.
//! * [`Health::verdict`] turns the numbers into one of five answers. A heartbeat older than the limit means "silent", and a
//!   position the protocol cannot produce means "broken". An endpoint that is alive and idle must call `beat()` on its
//!   ticks, or it reads as silent.
//! * [`recover`] is Ch. 12 Mode C for a dead channel: re-create the ring (a new generation, so every endpoint of the old one
//!   is refused until it attaches again), and after the third death in a row with no healthy spell in between, stop and
//!   report [`Recovery::Degraded`]. "Replay last message" is the producer's: [`crate::Producer::reattach`] then
//!   [`crate::Producer::replay_last`].
//!
//! The ledger row (`E_IPC_CHANNEL_DEAD`, Mode C) says "Recreate channel, replay last message, 3× fail → degraded". Whether
//! "3× fail" counts deaths or failed re-creations, and whether a healthy spell resets the count, is not written; this crate
//! counts consecutive deaths, resets on [`Ledger::healthy`], and degrades on the third (decision 0019).
//!
//! This crate does not decide *when* a ring is dead beyond that: how long "silent" is, which rings matter, and whether to
//! kill the process holding an end are the caller's (the watchdog, `sul-core`).

use crate::code::IpcCode;
use crate::error::IpcError;
use crate::layout::{
    OFF_CONSUMER_BEAT, OFF_CONSUMER_CLAIM, OFF_CORRUPT, OFF_DROPPED, OFF_PRODUCER_BEAT,
    OFF_PRODUCER_CLAIM, OFF_WOULD_BLOCK, Spec,
};
use crate::region::Region;
use crate::ring::{self, attach_info};
use core::sync::atomic::Ordering;
use sul_ipc_types::StreamName;

/// The third death in a row degrades the channel.
pub const DEGRADED_AFTER: u32 = 3;

/// What a ring's header and counters say, read at one moment (`now_ns` is the caller's clock reading).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Health {
    pub stream: StreamName,
    pub generation: u64,
    pub capacity: u32,
    pub head: u64,
    pub tail: u64,
    pub producer_held: bool,
    pub consumer_held: bool,
    /// `0`: never stamped.
    pub producer_beat_ns: u64,
    pub consumer_beat_ns: u64,
    /// Times the ring was full when the producer tried (flow control, not loss).
    pub would_block: u64,
    /// Messages the producer gave up on and dropped, counted.
    pub dropped: u64,
    /// Slots the consumer released as corrupt.
    pub corrupt: u64,
    pub now_ns: u64,
}

/// What [`Health::verdict`] decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Healthy,
    /// The producer's end is held and has not stamped within the limit.
    ProducerSilent,
    /// The consumer's end is held and has not stamped within the limit.
    ConsumerSilent,
    BothSilent,
    /// The positions are ones the protocol cannot produce: the channel is dead.
    Broken(&'static str),
}

impl Verdict {
    /// The ledger code, for the verdict that kills a channel. Silence is for the caller to act on (it may be a stalled
    /// process or a process doing something long).
    pub fn code(&self) -> Option<IpcCode> {
        matches!(self, Self::Broken(_)).then_some(IpcCode::ChannelDead)
    }
}

impl Health {
    /// Messages waiting. `None` when the positions are inconsistent.
    pub fn backlog(&self) -> Option<u64> {
        let waiting = self.head.checked_sub(self.tail)?;
        (waiting <= u64::from(self.capacity)).then_some(waiting)
    }

    /// Nanoseconds since the producer last stamped. `None` if it never has.
    pub fn producer_age_ns(&self) -> Option<u64> {
        age(self.now_ns, self.producer_beat_ns)
    }

    pub fn consumer_age_ns(&self) -> Option<u64> {
        age(self.now_ns, self.consumer_beat_ns)
    }

    /// `stale_after_ns`: how old a heartbeat may be. An end that is not held is not silent, it is absent: that is the
    /// caller's to know. An end that is held and has never stamped is not silent either (it has only just attached).
    pub fn verdict(&self, stale_after_ns: u64) -> Verdict {
        if self.tail > self.head {
            return Verdict::Broken("consumer position is ahead of the producer");
        }
        if self.backlog().is_none() {
            return Verdict::Broken("more messages are queued than the ring holds");
        }
        let silent =
            |held: bool, age: Option<u64>| held && age.is_some_and(|age| age > stale_after_ns);
        match (
            silent(self.producer_held, self.producer_age_ns()),
            silent(self.consumer_held, self.consumer_age_ns()),
        ) {
            (false, false) => Verdict::Healthy,
            (true, false) => Verdict::ProducerSilent,
            (false, true) => Verdict::ConsumerSilent,
            (true, true) => Verdict::BothSilent,
        }
    }
}

fn age(now: u64, beat: u64) -> Option<u64> {
    // A beat from the future (a clock that went back, or garbage) is age 0, never a huge wrapped number.
    (beat != 0).then(|| now.saturating_sub(beat))
}

/// Reads a ring's health. Writes nothing and takes no end. Errors are the header's: not live, not a ring, too small.
pub fn health<R: Region>(region: &R, now_ns: u64) -> Result<Health, IpcError> {
    let attached = attach_info(region)?;
    // Both ends are running while this reads: the order of the two position reads matters (see `observe_positions`).
    let (tail, head) = ring::observe_positions(region, attached.spec.capacity());
    Ok(Health {
        stream: attached.spec.stream(),
        generation: attached.generation,
        capacity: attached.spec.capacity(),
        head,
        tail,
        producer_held: region.load_u64(OFF_PRODUCER_CLAIM, Ordering::Relaxed) != 0,
        consumer_held: region.load_u64(OFF_CONSUMER_CLAIM, Ordering::Relaxed) != 0,
        producer_beat_ns: region.load_u64(OFF_PRODUCER_BEAT, Ordering::Relaxed),
        consumer_beat_ns: region.load_u64(OFF_CONSUMER_BEAT, Ordering::Relaxed),
        would_block: region.load_u64(OFF_WOULD_BLOCK, Ordering::Relaxed),
        dropped: region.load_u64(OFF_DROPPED, Ordering::Relaxed),
        corrupt: region.load_u64(OFF_CORRUPT, Ordering::Relaxed),
        now_ns,
    })
}

/// One channel's record of how many times in a row it has died.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ledger {
    deaths: u32,
}

impl Ledger {
    pub fn new() -> Self {
        Self::default()
    }

    /// Consecutive deaths so far.
    pub fn deaths(&self) -> u32 {
        self.deaths
    }

    pub fn is_degraded(&self) -> bool {
        self.deaths >= DEGRADED_AFTER
    }

    /// The channel has carried traffic since it was last re-created: the run of deaths is over. What counts as "carried
    /// traffic" is the caller's (a message sent and read on the new generation, say).
    pub fn healthy(&mut self) {
        self.deaths = 0;
    }
}

/// How a re-creation came out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recovery {
    /// The ring is new: attach both ends again (`reattach`), then replay the last message.
    Recreated { generation: u64, deaths: u32 },
    /// The channel has died [`DEGRADED_AFTER`] times in a row. The ring was left as it was and the caller runs without it
    /// (the ledger's "degraded"); a person or a restart of the pair has to clear it ([`Ledger::healthy`] after one).
    Degraded { deaths: u32 },
}

/// The recovery for `E_IPC_CHANNEL_DEAD`: counts the death in `ledger`, and re-creates the ring unless this was the third in
/// a row. Both ends must be stopped first (the caller's: kill and restart the process, or wait for its next tick), or the
/// producer and consumer will find the ring gone under them, which they handle but which loses what they were doing.
///
/// The error is the re-creation's own (a region too small for `spec`, a generation counter that cannot go up): the death
/// is counted anyway, because the channel is dead whether or not it could be remade.
pub fn recover<R: Region>(
    region: &R,
    spec: &Spec,
    ledger: &mut Ledger,
) -> Result<Recovery, IpcError> {
    ledger.deaths = ledger.deaths.saturating_add(1);
    if ledger.is_degraded() {
        return Ok(Recovery::Degraded {
            deaths: ledger.deaths,
        });
    }
    let generation = ring::recreate(region, spec)?;
    Ok(Recovery::Recreated {
        generation,
        deaths: ledger.deaths,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Health {
        Health {
            stream: StreamName::Telemetry,
            generation: 1,
            capacity: 8,
            head: 5,
            tail: 3,
            producer_held: true,
            consumer_held: true,
            producer_beat_ns: 900,
            consumer_beat_ns: 950,
            would_block: 0,
            dropped: 0,
            corrupt: 0,
            now_ns: 1000,
        }
    }

    #[test]
    fn a_fresh_beat_is_healthy_and_the_backlog_is_head_minus_tail() {
        let h = sample();
        assert_eq!(h.backlog(), Some(2));
        assert_eq!(h.producer_age_ns(), Some(100));
        assert_eq!(h.consumer_age_ns(), Some(50));
        assert_eq!(h.verdict(500), Verdict::Healthy);
    }

    #[test]
    fn silence_is_older_than_the_limit_and_only_for_a_held_end() {
        let mut h = sample();
        h.producer_beat_ns = 100; // age 900
        assert_eq!(h.verdict(899), Verdict::ProducerSilent);
        assert_eq!(
            h.verdict(900),
            Verdict::Healthy,
            "exactly the limit is not older than it"
        );
        h.consumer_beat_ns = 100;
        assert_eq!(h.verdict(899), Verdict::BothSilent);
        h.producer_beat_ns = 990;
        assert_eq!(h.verdict(899), Verdict::ConsumerSilent);
        h.consumer_held = false;
        assert_eq!(
            h.verdict(899),
            Verdict::Healthy,
            "an end nobody holds is absent, not silent"
        );
    }

    #[test]
    fn an_end_that_never_stamped_is_not_silent() {
        let mut h = sample();
        h.producer_beat_ns = 0;
        h.consumer_beat_ns = 0;
        assert_eq!(h.producer_age_ns(), None);
        assert_eq!(h.verdict(0), Verdict::Healthy);
    }

    #[test]
    fn a_beat_from_the_future_is_age_zero() {
        let mut h = sample();
        h.producer_beat_ns = 5000;
        assert_eq!(h.producer_age_ns(), Some(0));
        assert_eq!(h.verdict(100), Verdict::Healthy);
    }

    #[test]
    fn each_impossible_position_says_which_it_is() {
        let mut h = sample();
        h.tail = 6; // past the head (5)
        assert_eq!(
            h.verdict(u64::MAX),
            Verdict::Broken("consumer position is ahead of the producer")
        );
        h = sample();
        h.head = 3 + 9; // more than the ring (8) queued
        assert_eq!(
            h.verdict(u64::MAX),
            Verdict::Broken("more messages are queued than the ring holds")
        );
    }

    #[test]
    fn impossible_positions_are_broken_and_carry_the_channel_dead_code() {
        let mut h = sample();
        h.tail = 6;
        assert_eq!(h.backlog(), None);
        let verdict = h.verdict(u64::MAX);
        assert!(matches!(verdict, Verdict::Broken(_)));
        assert_eq!(verdict.code(), Some(IpcCode::ChannelDead));
        h = sample();
        h.head = 3 + 9; // one more than the capacity
        assert!(matches!(h.verdict(u64::MAX), Verdict::Broken(_)));
        h.head = 3 + 8; // exactly full is fine
        assert_eq!(h.backlog(), Some(8));
        assert_eq!(h.verdict(u64::MAX), Verdict::Healthy);
        assert_eq!(Verdict::ProducerSilent.code(), None);
        assert_eq!(Verdict::Healthy.code(), None);
    }
}
