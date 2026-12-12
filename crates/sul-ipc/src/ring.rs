//! The ring protocol: making a ring, attaching to it, and the two ends ([`Producer`], [`Consumer`]).
//!
//! **One producer, one consumer, per ring** (Ch. 7 §2.3: "each stream has its own ring with its own producer/consumer
//! pair"). That is what makes it wait-free: nobody retries, nobody takes a lock, no compare-and-swap is on the hot path.
//! The producer owns `head`, the consumer owns `tail`, and each reads the other's with `Acquire`.
//!
//! **Publish after write.** The producer fills a slot completely and only then moves `head` (one `Release` store, which
//! also publishes a whole batch at once: [`Producer::try_push_batch`]). The consumer therefore never sees a half-written
//! slot of a healthy producer, and a producer that dies mid-write leaves nothing visible: the half-written slot is beyond
//! `head`, and the next producer overwrites it. A slot below `head` that is not `Full` is corruption, and the consumer
//! releases it and says so ([`IpcError::Corrupt`]). The spec's wording for this part ("a batch CAS", "stale-slot
//! recovery by heartbeat") describes a design where the producer claims slots before filling them; that design needs the
//! recovery because it can leave a claimed slot empty, this one cannot (decision 0019).
//!
//! **Backpressure, not loss.** A full ring is [`IpcError::WouldBlock`], and nothing already queued is touched. A
//! producer that must not wait calls [`Producer::push_or_drop`], which retries a bounded number of times and then drops
//! the message *and counts it* in the ring itself, where the health check and `sul-ipc dump` can see it.
//!
//! **A ring can be re-made.** [`recreate`] bumps the generation and clears the ring; every endpoint compares the
//! generation on each call and gets [`IpcError::StaleGeneration`] until it attaches again. That is the recovery for a dead
//! channel (Ch. 12 Mode C) and it is the supervisor's ([`crate::supervise`]).
//!
//! **Nothing here can be unsafe**, in the language's sense, and nothing here trusts the memory. Everything in the section is
//! written by another process: positions are checked against each other and against the capacity before a slot is
//! touched, a slot's length and sequence are checked before its bytes are handed out, and a failed check is an error, not
//! a panic. The worst a hostile peer can do is make messages be lost or the channel be declared dead.

use crate::clock::Clock;
use crate::error::{IpcError, Role};
use crate::layout::{
    BLOCK, HEADER_BYTES, MAGIC, OFF_CAPACITY, OFF_CONSUMER_BEAT, OFF_CONSUMER_CLAIM, OFF_CORRUPT,
    OFF_DROPPED, OFF_GENERATION, OFF_HEAD, OFF_MAGIC, OFF_PRODUCER_BEAT, OFF_PRODUCER_CLAIM,
    OFF_SLOT_BYTES, OFF_STATE, OFF_TAIL, OFF_VERSION_STREAM, OFF_WOULD_BLOCK, RING_LIVE,
    RING_NOT_LIVE, SLOT_LEN, SLOT_PAYLOAD, SLOT_SEQ, SLOT_STATE, SLOT_TIMESTAMP, Spec, VERSION,
    version_stream_word,
};
use crate::region::Region;
use core::num::NonZeroU64;
use core::sync::atomic::{Ordering, fence};
use std::sync::Arc;
use sul_ipc_types::{SlotState, StreamName};

/// What a ring's header says it is, once the checks pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attached {
    pub spec: Spec,
    pub generation: u64,
}

fn check_region<R: Region>(region: &R, spec: &Spec) -> Result<(), IpcError> {
    if !region.alignment().is_multiple_of(BLOCK) {
        return Err(IpcError::BadSection("region is not aligned to 128 bytes"));
    }
    if region.len() < spec.section_bytes() {
        return Err(IpcError::BadSection("region is smaller than the ring"));
    }
    Ok(())
}

fn setup<R: Region>(region: &R, spec: &Spec, replace: bool) -> Result<u64, IpcError> {
    check_region(region, spec)?;
    if !replace && region.load_u32(OFF_STATE, Ordering::Acquire) == RING_LIVE {
        return Err(IpcError::BadSection(
            "ring is already live (use `recreate` to replace it)",
        ));
    }
    // The generation only goes up, even when the old header is garbage: an endpoint of the old ring must never match.
    let generation = region
        .load_u64(OFF_GENERATION, Ordering::Acquire)
        .checked_add(1)
        .ok_or(IpcError::BadSection("generation counter is exhausted"))?;

    // Not live first, so an endpoint that looks now is refused, then the new generation, then everything else.
    region.store_u32(OFF_STATE, RING_NOT_LIVE, Ordering::SeqCst);
    region.store_u64(OFF_GENERATION, generation, Ordering::SeqCst);
    region.store_u32(OFF_MAGIC, MAGIC, Ordering::Relaxed);
    region.store_u32(
        OFF_VERSION_STREAM,
        version_stream_word(spec.stream()),
        Ordering::Relaxed,
    );
    region.store_u32(OFF_CAPACITY, spec.capacity(), Ordering::Relaxed);
    region.store_u32(OFF_SLOT_BYTES, spec.slot_bytes(), Ordering::Relaxed);
    for offset in [
        OFF_HEAD,
        OFF_PRODUCER_CLAIM,
        OFF_PRODUCER_BEAT,
        OFF_WOULD_BLOCK,
        OFF_DROPPED,
        OFF_TAIL,
        OFF_CONSUMER_CLAIM,
        OFF_CONSUMER_BEAT,
        OFF_CORRUPT,
    ] {
        region.store_u64(offset, 0, Ordering::Relaxed);
    }
    // Every slot header is cleared, so nothing from the old ring can be read as a message. The payload bytes are not: they
    // are overwritten as the new ring fills, and everyone who can map the section could read them before.
    for position in 0..u64::from(spec.capacity()) {
        let base = spec.slot_offset(position);
        region.store_u8(base + SLOT_STATE, SlotState::Empty as u8, Ordering::Relaxed);
        region.store_u64(base + SLOT_SEQ, 0, Ordering::Relaxed);
        region.store_u64(base + SLOT_TIMESTAMP, 0, Ordering::Relaxed);
        region.store_u32(base + SLOT_LEN, 0, Ordering::Relaxed);
    }
    // Live last: everything above is visible to whoever sees this.
    region.store_u32(OFF_STATE, RING_LIVE, Ordering::SeqCst);
    Ok(generation)
}

/// Sets up a ring in a region that has none. Refuses a region whose ring is live (a second host must not take a ring from
/// the first): use [`recreate`] for that. Returns the generation, 1 for a fresh region.
///
/// Nothing may be attached while a ring is made or re-made. The caller owns that: the host makes the rings before anyone
/// attaches, and re-makes one only after the supervisor has stopped both ends.
pub fn create<R: Region>(region: &R, spec: &Spec) -> Result<u64, IpcError> {
    setup(region, spec, false)
}

/// Re-makes a ring: empties it, clears both claims and the counters, and bumps the generation so every endpoint attached to
/// the old one is refused. The recovery for a dead channel. Messages still queued are lost.
pub fn recreate<R: Region>(region: &R, spec: &Spec) -> Result<u64, IpcError> {
    setup(region, spec, true)
}

/// Reads and checks a ring's header: live, magic, version, stream, geometry, and a region big enough. Nothing is written.
pub fn attach_info<R: Region>(region: &R) -> Result<Attached, IpcError> {
    if !region.alignment().is_multiple_of(BLOCK) {
        return Err(IpcError::BadSection("region is not aligned to 128 bytes"));
    }
    if region.len() < HEADER_BYTES {
        return Err(IpcError::BadSection("region is smaller than a ring header"));
    }
    if region.load_u32(OFF_STATE, Ordering::Acquire) != RING_LIVE {
        return Err(IpcError::NotLive);
    }
    if region.load_u32(OFF_MAGIC, Ordering::Relaxed) != MAGIC {
        return Err(IpcError::BadSection("ring header magic does not match"));
    }
    let word = region.load_u32(OFF_VERSION_STREAM, Ordering::Relaxed);
    if word & 0xffff != u32::from(VERSION) {
        return Err(IpcError::BadSection("ring header version is unsupported"));
    }
    if word >> 24 != 0 {
        return Err(IpcError::BadSection(
            "ring header reserved byte is not zero",
        ));
    }
    let stream = StreamName::from_u8(((word >> 16) & 0xff) as u8)
        .ok_or(IpcError::BadSection("ring header names an unknown stream"))?;
    let spec = Spec::new(
        stream,
        region.load_u32(OFF_CAPACITY, Ordering::Relaxed),
        region.load_u32(OFF_SLOT_BYTES, Ordering::Relaxed),
    )?;
    check_region(region, &spec)?;
    Ok(Attached {
        spec,
        generation: region.load_u64(OFF_GENERATION, Ordering::Acquire),
    })
}

/// Whether a producer's batch of messages was queued or dropped (see [`Producer::push_or_drop`]).
#[must_use = "a dropped message has been counted but is lost: check which"]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pushed {
    Sent,
    /// The ring stayed full through every attempt, so the message was dropped and counted.
    Dropped,
}

fn claim<R: Region>(
    region: &R,
    offset: usize,
    token: NonZeroU64,
    role: Role,
    force: bool,
) -> Result<(), IpcError> {
    if force {
        region.store_u64(offset, token.get(), Ordering::SeqCst);
        return Ok(());
    }
    region
        .compare_exchange_u64(offset, 0, token.get())
        .map(|_| ())
        .map_err(|_| IpcError::RoleTaken(role))
}

fn live_and_current<R: Region>(region: &R, generation: u64) -> Result<(), IpcError> {
    if region.load_u32(OFF_STATE, Ordering::Acquire) != RING_LIVE {
        return Err(IpcError::NotLive);
    }
    let current = region.load_u64(OFF_GENERATION, Ordering::Acquire);
    if current != generation {
        return Err(IpcError::StaleGeneration {
            attached: generation,
            current,
        });
    }
    Ok(())
}

/// A slot a non-consuming read got a consistent copy of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeekedSlot {
    pub position: u64,
    /// `Full` (not read yet), `Reading` or `Free` (read already, and not yet overwritten).
    pub state: SlotState,
    pub timestamp_ns: u64,
    pub bytes: Vec<u8>,
}

/// The newest messages of a ring, read without taking them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peeked {
    pub attached: Attached,
    pub head: u64,
    pub tail: u64,
    /// Oldest first. Includes messages already consumed, while their slots have not been reused.
    pub slots: Vec<PeekedSlot>,
    /// Slots in the range that were not a consistent message (overwritten while being copied, or not valid): left out.
    pub torn: usize,
}

/// Reads `(tail, head)` for a reader that holds neither end (`peek`, `health`), while both ends keep moving.
///
/// Reading `head` and then `tail` is wrong for such a reader: the consumer can advance between the two loads, and a healthy
/// ring then *looks* as if `tail > head`, which is the signature of a dead channel. The order that cannot lie is `tail`,
/// then `head` (both only ever go up, and `tail <= head` at every moment, so a `head` read after a `tail` is never behind
/// it), then `tail` again. The bound that needs the second `tail` is "no more than a ring queued": `head` was read after
/// the first `tail`, so it can legitimately be more than `capacity` past it, but never more than `capacity` past the tail as
/// it stands afterwards.
///
/// A pair that violates either bound is returned as read (`tail` past `head`, or `head` more than a ring past the later
/// `tail`), so the caller's own checks report it as broken. A pair that does
/// not is returned with `tail` raised to `head - capacity` if the first read was that far behind: `tail` moves one at a
/// time, so that is a value it really had.
pub(crate) fn observe_positions<R: Region>(region: &R, capacity: u32) -> (u64, u64) {
    let capacity = u64::from(capacity);
    let tail_before = region.load_u64(OFF_TAIL, Ordering::Acquire);
    let head = region.load_u64(OFF_HEAD, Ordering::Acquire);
    let tail_after = region.load_u64(OFF_TAIL, Ordering::Acquire);
    if head.saturating_sub(tail_after) > capacity {
        return (tail_after, head);
    }
    // If `tail_before > head` (impossible: a lie in shared memory) `head - capacity` is below it, so it comes back as read.
    (tail_before.max(head.saturating_sub(capacity)), head)
}

/// Reads up to the newest `last` messages of a ring **without consuming them** and without holding either end: this is what
/// `sul-ipc dump` does, and what makes a telemetry ring "multi-consumer" for diagnostics (Ch. 7 §2.3, §2.4) while it keeps
/// exactly one consumer that owns the read position. Safe to call at any time from any process: a slot the producer
/// overwrites while it is being copied is detected (a sequence-lock check: the state and sequence are read before and
/// after the copy) and left out, and counted in [`Peeked::torn`], rather than returned half old and half new.
pub fn peek<R: Region>(region: &R, last: usize) -> Result<Peeked, IpcError> {
    let attached = attach_info(region)?;
    let spec = attached.spec;
    let capacity = u64::from(spec.capacity());
    let (tail, head) = observe_positions(region, spec.capacity());
    if tail > head {
        return Err(IpcError::Broken(
            "consumer position is ahead of the producer",
        ));
    }
    if head - tail > capacity {
        return Err(IpcError::Broken(
            "more messages are queued than the ring holds",
        ));
    }
    let count = (last as u64).min(head).min(capacity);
    let mut slots = Vec::with_capacity(count.min(1 << 16) as usize);
    let mut torn = 0;
    for position in head - count..head {
        match peek_slot(region, &spec, position) {
            Some(slot) => slots.push(slot),
            None => torn += 1,
        }
    }
    Ok(Peeked {
        attached,
        head,
        tail,
        slots,
        torn,
    })
}

fn readable(state: u8) -> Option<SlotState> {
    match SlotState::from_u8(state) {
        Some(state @ (SlotState::Full | SlotState::Reading | SlotState::Free)) => Some(state),
        _ => None,
    }
}

fn peek_slot<R: Region>(region: &R, spec: &Spec, position: u64) -> Option<PeekedSlot> {
    let base = spec.slot_offset(position);
    let state = readable(region.load_u8(base + SLOT_STATE, Ordering::Acquire))?;
    if region.load_u64(base + SLOT_SEQ, Ordering::Relaxed) != position {
        return None;
    }
    let len = region.load_u32(base + SLOT_LEN, Ordering::Relaxed) as usize;
    if len > spec.payload_capacity() {
        return None;
    }
    let timestamp_ns = region.load_u64(base + SLOT_TIMESTAMP, Ordering::Relaxed);
    let mut bytes = vec![0u8; len];
    region.copy_out(base + SLOT_PAYLOAD, &mut bytes);
    // The sequence-lock check: if the producer began overwriting this slot while it was copied, the `Writing` store it makes
    // first is visible here (the producer's release fence pairs with this acquire fence), and so is the new sequence.
    fence(Ordering::Acquire);
    readable(region.load_u8(base + SLOT_STATE, Ordering::Acquire))?;
    if region.load_u64(base + SLOT_SEQ, Ordering::Relaxed) != position {
        return None;
    }
    Some(PeekedSlot {
        position,
        state,
        timestamp_ns,
        bytes,
    })
}

/// The sending end of a ring.
pub struct Producer<R: Region, C: Clock> {
    region: Arc<R>,
    clock: C,
    spec: Spec,
    generation: u64,
    token: NonZeroU64,
    /// The next position to publish. The producer is the only writer of `head`, so this is always the shared value.
    head: u64,
    would_block: u64,
    dropped: u64,
    /// Whether [`Producer::retain_last`] was asked for.
    retain: bool,
    /// The last message sent, kept for [`Producer::replay_last`] when `retain` is set. `None` means nothing has been sent
    /// yet; `Some` of an empty buffer is a message that really was empty.
    last: Option<Vec<u8>>,
}

impl<R: Region, C: Clock> Producer<R, C> {
    /// Takes the producer end. `token` names the holder (the process id, say; any non-zero number) and is what the health
    /// check reports. [`IpcError::RoleTaken`] if the end is held.
    pub fn attach(region: Arc<R>, clock: C, token: NonZeroU64) -> Result<Self, IpcError> {
        Self::open(region, clock, token, false)
    }

    /// Takes the producer end from a holder that is gone: a producer that crashed does not release its claim. **Only after
    /// the old holder is known to be dead** (the watchdog killed it); two live producers on one ring corrupt it. The new
    /// producer carries on from the ring's own `head`, so nothing queued is lost.
    pub fn take_over(region: Arc<R>, clock: C, token: NonZeroU64) -> Result<Self, IpcError> {
        Self::open(region, clock, token, true)
    }

    fn open(region: Arc<R>, clock: C, token: NonZeroU64, force: bool) -> Result<Self, IpcError> {
        let Attached { spec, generation } = attach_info(&*region)?;
        claim(&*region, OFF_PRODUCER_CLAIM, token, Role::Producer, force)?;
        // Read after the claim: a re-creation between the two would have bumped the generation, which every call checks.
        let head = region.load_u64(OFF_HEAD, Ordering::Acquire);
        let would_block = region.load_u64(OFF_WOULD_BLOCK, Ordering::Relaxed);
        let dropped = region.load_u64(OFF_DROPPED, Ordering::Relaxed);
        Ok(Self {
            region,
            clock,
            spec,
            generation,
            token,
            head,
            would_block,
            dropped,
            retain: false,
            last: None,
        })
    }

    /// Attaches again to a ring that was re-created ([`IpcError::StaleGeneration`]): takes the producer end of the new
    /// generation and starts from its empty `head`. The kept message ([`Producer::retain_last`]) survives, so
    /// [`Producer::replay_last`] can send it. Does nothing if the ring has not been re-created.
    pub fn reattach(&mut self) -> Result<(), IpcError> {
        let region = Arc::clone(&self.region);
        let Attached { spec, generation } = attach_info(&*region)?;
        if generation == self.generation {
            return Ok(());
        }
        if spec != self.spec {
            return Err(IpcError::BadSection(
                "the re-created ring has a different size",
            ));
        }
        claim(
            &*region,
            OFF_PRODUCER_CLAIM,
            self.token,
            Role::Producer,
            false,
        )?;
        self.generation = generation;
        self.head = region.load_u64(OFF_HEAD, Ordering::Acquire);
        self.would_block = region.load_u64(OFF_WOULD_BLOCK, Ordering::Relaxed);
        self.dropped = region.load_u64(OFF_DROPPED, Ordering::Relaxed);
        Ok(())
    }

    /// Keeps a copy of the last message sent, so [`Producer::replay_last`] can send it again to a re-created ring (the
    /// Control stream: Ch. 12, "replay last message"). Costs one buffer of at most a slot.
    pub fn retain_last(mut self) -> Self {
        self.retain = true;
        self
    }

    pub fn spec(&self) -> &Spec {
        &self.spec
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Messages published so far (the position of the next one).
    pub fn position(&self) -> u64 {
        self.head
    }

    pub fn would_block_count(&self) -> u64 {
        self.would_block
    }

    pub fn dropped_count(&self) -> u64 {
        self.dropped
    }

    /// Room for how many more messages right now.
    pub fn free_slots(&self) -> Result<u64, IpcError> {
        let tail = self.region.load_u64(OFF_TAIL, Ordering::Acquire);
        if tail > self.head {
            return Err(IpcError::Broken(
                "consumer position is ahead of the producer",
            ));
        }
        let used = self.head - tail;
        let capacity = u64::from(self.spec.capacity());
        if used > capacity {
            return Err(IpcError::Broken(
                "more messages are queued than the ring holds",
            ));
        }
        Ok(capacity - used)
    }

    /// Stamps the producer heartbeat without sending anything, for a producer that is alive and idle.
    pub fn beat(&self) {
        self.region
            .store_u64(OFF_PRODUCER_BEAT, self.clock.now_ns(), Ordering::Relaxed);
    }

    fn write_slot(&self, position: u64, payload: &[u8], now: u64) {
        let region = &*self.region;
        let base = self.spec.slot_offset(position);
        region.store_u8(
            base + SLOT_STATE,
            SlotState::Writing as u8,
            Ordering::Relaxed,
        );
        // The non-consuming reader copies a slot and then checks it did not change (a seqlock): the `Writing` store must be
        // visible to it before any byte below is.
        fence(Ordering::Release);
        region.store_u64(base + SLOT_SEQ, position, Ordering::Relaxed);
        region.store_u64(base + SLOT_TIMESTAMP, now, Ordering::Relaxed);
        region.store_u32(base + SLOT_LEN, payload.len() as u32, Ordering::Relaxed);
        region.copy_in(base + SLOT_PAYLOAD, payload);
        region.store_u8(base + SLOT_STATE, SlotState::Full as u8, Ordering::Release);
    }

    fn check_payload(&self, payload: &[u8]) -> Result<(), IpcError> {
        let max = self.spec.payload_capacity();
        if payload.len() > max {
            return Err(IpcError::Oversized {
                len: payload.len(),
                max,
            });
        }
        Ok(())
    }

    fn count_would_block(&mut self) {
        self.would_block += 1;
        self.region
            .store_u64(OFF_WOULD_BLOCK, self.would_block, Ordering::Relaxed);
    }

    fn remember(&mut self, payload: &[u8]) {
        if self.retain {
            let kept = self.last.get_or_insert_with(Vec::new);
            kept.clear();
            kept.extend_from_slice(payload);
        }
    }

    /// Queues one message. [`IpcError::WouldBlock`] when the ring is full, with nothing changed.
    pub fn try_push(&mut self, payload: &[u8]) -> Result<(), IpcError> {
        live_and_current(&*self.region, self.generation)?;
        self.check_payload(payload)?;
        if self.free_slots()? == 0 {
            self.count_would_block();
            return Err(IpcError::WouldBlock);
        }
        let now = self.clock.now_ns();
        self.write_slot(self.head, payload, now);
        self.head += 1;
        // The one store that makes the message visible.
        self.region
            .store_u64(OFF_HEAD, self.head, Ordering::Release);
        self.region
            .store_u64(OFF_PRODUCER_BEAT, now, Ordering::Relaxed);
        self.remember(payload);
        Ok(())
    }

    /// Queues all of `payloads` or none of them, and makes them visible with a single store. [`IpcError::WouldBlock`] when
    /// they do not all fit; [`IpcError::Oversized`] when any one is too big (nothing is queued then either).
    pub fn try_push_batch(&mut self, payloads: &[&[u8]]) -> Result<(), IpcError> {
        live_and_current(&*self.region, self.generation)?;
        for payload in payloads {
            self.check_payload(payload)?;
        }
        if payloads.is_empty() {
            return Ok(());
        }
        if self.free_slots()? < payloads.len() as u64 {
            self.count_would_block();
            return Err(IpcError::WouldBlock);
        }
        let now = self.clock.now_ns();
        for (offset, payload) in payloads.iter().enumerate() {
            self.write_slot(self.head + offset as u64, payload, now);
        }
        self.head += payloads.len() as u64;
        self.region
            .store_u64(OFF_HEAD, self.head, Ordering::Release);
        self.region
            .store_u64(OFF_PRODUCER_BEAT, now, Ordering::Relaxed);
        if let Some(last) = payloads.last() {
            self.remember(last);
        }
        Ok(())
    }

    /// For a producer that must not wait (telemetry, token deltas): tries up to `attempts` times (at least once), calling
    /// `pause` between tries (a spin hint or a yield), and when the ring is still full drops the message and counts it in
    /// the ring ([`Producer::dropped_count`], and in the health check). The loss is visible, never silent.
    pub fn push_or_drop(
        &mut self,
        payload: &[u8],
        attempts: u32,
        mut pause: impl FnMut(),
    ) -> Result<Pushed, IpcError> {
        for attempt in 0..attempts.max(1) {
            if attempt > 0 {
                pause();
            }
            match self.try_push(payload) {
                Ok(()) => return Ok(Pushed::Sent),
                Err(IpcError::WouldBlock) => {}
                Err(other) => return Err(other),
            }
        }
        self.dropped += 1;
        self.region
            .store_u64(OFF_DROPPED, self.dropped, Ordering::Relaxed);
        Ok(Pushed::Dropped)
    }

    /// Sends the last message again (after the ring was re-created and this producer attached to it). `Ok(false)` when
    /// nothing was kept, which is also what happens when [`Producer::retain_last`] was not asked for.
    pub fn replay_last(&mut self) -> Result<bool, IpcError> {
        let Some(last) = self.last.take() else {
            return Ok(false);
        };
        let result = self.try_push(&last);
        // `try_push` keeps a copy of what it sent, so on success `self.last` already holds it again; on failure put it back.
        if self.last.is_none() {
            self.last = Some(last);
        }
        result.map(|()| true)
    }

    /// The message kept by [`Producer::retain_last`]: `None` until one has been sent (or when it was not asked for). A
    /// message that was sent empty is `Some` of an empty slice.
    pub fn last_message(&self) -> Option<&[u8]> {
        self.last.as_deref()
    }
}

impl<R: Region, C: Clock> Drop for Producer<R, C> {
    /// Gives the end back. If the ring was re-created meanwhile the claim is not ours any more and this does nothing (even
    /// when the new holder has the same token: that is the same process attaching again, and it must keep its end).
    fn drop(&mut self) {
        if self.region.load_u64(OFF_GENERATION, Ordering::Acquire) == self.generation {
            let _ = self
                .region
                .compare_exchange_u64(OFF_PRODUCER_CLAIM, self.token.get(), 0);
        }
    }
}

impl<R: Region, C: Clock> core::fmt::Debug for Producer<R, C> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Producer")
            .field("stream", &self.spec.stream())
            .field("generation", &self.generation)
            .field("position", &self.head)
            .finish()
    }
}

/// The receiving end of a ring.
pub struct Consumer<R: Region, C: Clock> {
    region: Arc<R>,
    clock: C,
    spec: Spec,
    generation: u64,
    token: NonZeroU64,
    /// The next position to read. The consumer is the only writer of `tail`.
    tail: u64,
    corrupt: u64,
}

impl<R: Region, C: Clock> Consumer<R, C> {
    /// Takes the consumer end ([`IpcError::RoleTaken`] if it is held). See [`Producer::attach`].
    pub fn attach(region: Arc<R>, clock: C, token: NonZeroU64) -> Result<Self, IpcError> {
        Self::open(region, clock, token, false)
    }

    /// Takes the consumer end from a holder that is gone. See [`Producer::take_over`]. Reading carries on from the ring's
    /// own `tail`, so the messages the old consumer had not read are still there.
    pub fn take_over(region: Arc<R>, clock: C, token: NonZeroU64) -> Result<Self, IpcError> {
        Self::open(region, clock, token, true)
    }

    fn open(region: Arc<R>, clock: C, token: NonZeroU64, force: bool) -> Result<Self, IpcError> {
        let Attached { spec, generation } = attach_info(&*region)?;
        claim(&*region, OFF_CONSUMER_CLAIM, token, Role::Consumer, force)?;
        let tail = region.load_u64(OFF_TAIL, Ordering::Acquire);
        let corrupt = region.load_u64(OFF_CORRUPT, Ordering::Relaxed);
        Ok(Self {
            region,
            clock,
            spec,
            generation,
            token,
            tail,
            corrupt,
        })
    }

    /// Attaches again to a ring that was re-created ([`IpcError::StaleGeneration`]). See [`Producer::reattach`].
    pub fn reattach(&mut self) -> Result<(), IpcError> {
        let region = Arc::clone(&self.region);
        let Attached { spec, generation } = attach_info(&*region)?;
        if generation == self.generation {
            return Ok(());
        }
        if spec != self.spec {
            return Err(IpcError::BadSection(
                "the re-created ring has a different size",
            ));
        }
        claim(
            &*region,
            OFF_CONSUMER_CLAIM,
            self.token,
            Role::Consumer,
            false,
        )?;
        self.generation = generation;
        self.tail = region.load_u64(OFF_TAIL, Ordering::Acquire);
        self.corrupt = region.load_u64(OFF_CORRUPT, Ordering::Relaxed);
        Ok(())
    }

    pub fn spec(&self) -> &Spec {
        &self.spec
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Messages read (or released as corrupt) so far: the position of the next one.
    pub fn position(&self) -> u64 {
        self.tail
    }

    pub fn corrupt_count(&self) -> u64 {
        self.corrupt
    }

    /// Messages waiting.
    pub fn backlog(&self) -> Result<u64, IpcError> {
        let head = self.region.load_u64(OFF_HEAD, Ordering::Acquire);
        self.check_positions(head)?;
        Ok(head - self.tail)
    }

    /// Stamps the consumer heartbeat without reading, for a consumer that is alive and idle.
    pub fn beat(&self) {
        self.region
            .store_u64(OFF_CONSUMER_BEAT, self.clock.now_ns(), Ordering::Relaxed);
    }

    fn check_positions(&self, head: u64) -> Result<(), IpcError> {
        if head < self.tail {
            return Err(IpcError::Broken("producer position is behind the consumer"));
        }
        if head - self.tail > u64::from(self.spec.capacity()) {
            return Err(IpcError::Broken(
                "more messages are queued than the ring holds",
            ));
        }
        Ok(())
    }

    fn release(&mut self, base: usize) {
        self.region
            .store_u8(base + SLOT_STATE, SlotState::Free as u8, Ordering::Relaxed);
        self.tail += 1;
        // The one store that gives the slot back to the producer.
        self.region
            .store_u64(OFF_TAIL, self.tail, Ordering::Release);
    }

    fn corrupt_slot(&mut self, base: usize, reason: &'static str) -> IpcError {
        let index = self.tail;
        self.corrupt += 1;
        self.region
            .store_u64(OFF_CORRUPT, self.corrupt, Ordering::Relaxed);
        self.release(base);
        IpcError::Corrupt { index, reason }
    }

    /// Reads the oldest message where it is (no copy when the region shares memory) and hands its bytes to `read`, then
    /// releases the slot. The slot is released whether or not `read` likes the bytes, so one bad message cannot wedge the
    /// ring. [`IpcError::Empty`] when nothing is queued.
    ///
    /// A slot that fails its checks is released and reported as [`IpcError::Corrupt`] (its message is lost; the next call
    /// reads the next one). An inconsistent ring is [`IpcError::Broken`], with nothing read or released.
    pub fn try_pop_with<T>(&mut self, read: impl FnOnce(&[u8]) -> T) -> Result<T, IpcError> {
        live_and_current(&*self.region, self.generation)?;
        let head = self.region.load_u64(OFF_HEAD, Ordering::Acquire);
        self.check_positions(head)?;
        if head == self.tail {
            return Err(IpcError::Empty);
        }
        let base = self.spec.slot_offset(self.tail);
        let region = &*self.region;
        if region.load_u8(base + SLOT_STATE, Ordering::Acquire) != SlotState::Full as u8 {
            return Err(self.corrupt_slot(base, "slot below the producer position is not full"));
        }
        if region.load_u64(base + SLOT_SEQ, Ordering::Relaxed) != self.tail {
            return Err(self.corrupt_slot(base, "slot sequence does not match the read position"));
        }
        let len = region.load_u32(base + SLOT_LEN, Ordering::Relaxed) as usize;
        if len > self.spec.payload_capacity() {
            return Err(self.corrupt_slot(base, "slot length exceeds the slot"));
        }
        region.store_u8(
            base + SLOT_STATE,
            SlotState::Reading as u8,
            Ordering::Relaxed,
        );
        let value = region.with_bytes(base + SLOT_PAYLOAD, len, read);
        self.release(base);
        let now = self.clock.now_ns();
        self.region
            .store_u64(OFF_CONSUMER_BEAT, now, Ordering::Relaxed);
        Ok(value)
    }

    /// Like [`Consumer::try_pop_with`], copying the message into `out` (replacing what it held).
    pub fn try_pop(&mut self, out: &mut Vec<u8>) -> Result<(), IpcError> {
        self.try_pop_with(|bytes| {
            out.clear();
            out.extend_from_slice(bytes);
        })
    }

    /// The timestamp the producer stamped on the oldest queued message, without reading it. `None` when empty or when the
    /// slot is not valid (the next `try_pop_with` will say why).
    pub fn peek_timestamp(&self) -> Option<u64> {
        let head = self.region.load_u64(OFF_HEAD, Ordering::Acquire);
        if self.check_positions(head).is_err() || head == self.tail {
            return None;
        }
        let base = self.spec.slot_offset(self.tail);
        let region = &*self.region;
        (region.load_u8(base + SLOT_STATE, Ordering::Acquire) == SlotState::Full as u8
            && region.load_u64(base + SLOT_SEQ, Ordering::Relaxed) == self.tail)
            .then(|| region.load_u64(base + SLOT_TIMESTAMP, Ordering::Relaxed))
    }
}

impl<R: Region, C: Clock> Drop for Consumer<R, C> {
    fn drop(&mut self) {
        if self.region.load_u64(OFF_GENERATION, Ordering::Acquire) == self.generation {
            let _ = self
                .region
                .compare_exchange_u64(OFF_CONSUMER_CLAIM, self.token.get(), 0);
        }
    }
}

impl<R: Region, C: Clock> core::fmt::Debug for Consumer<R, C> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Consumer")
            .field("stream", &self.spec.stream())
            .field("generation", &self.generation)
            .field("position", &self.tail)
            .finish()
    }
}
