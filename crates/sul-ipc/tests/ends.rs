//! The corners of the two ends: re-creation, re-attaching, giving an end back, the guards on the cheap look at the next
//! timestamp, and the order the producer writes a slot in.
//!
//! Each test here pins one behaviour that an earlier deliberate-bug run showed nothing else pinned. The seqlock tests use a
//! region that lets the test act *during* a copy, which is the only deterministic way to be a producer overwriting a slot
//! while `peek` reads it.

use core::num::NonZeroU64;
use core::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use sul_ipc::layout::{
    HEADER_BYTES, OFF_CONSUMER_BEAT, OFF_CONSUMER_CLAIM, OFF_CORRUPT, OFF_DROPPED, OFF_HEAD,
    OFF_PRODUCER_BEAT, OFF_PRODUCER_CLAIM, OFF_STATE, OFF_TAIL, OFF_WOULD_BLOCK,
};
use sul_ipc::{
    Consumer, HeapRegion, IpcError, ManualClock, Producer, Pushed, Region, Role, Spec, StreamName,
    create, health, peek, recreate,
};
use sul_ipc_types::SlotState;

fn tok(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}

fn spec(capacity: u32, slot_bytes: u32) -> Spec {
    Spec::new(StreamName::Control, capacity, slot_bytes).unwrap()
}

fn new_ring(spec: &Spec) -> Arc<HeapRegion> {
    let region = Arc::new(HeapRegion::new(spec.section_bytes()));
    assert_eq!(create(&*region, spec), Ok(1));
    region
}

fn clock() -> Arc<ManualClock> {
    Arc::new(ManualClock::new(1_000))
}

type Prod = Producer<HeapRegion, Arc<ManualClock>>;
type Cons = Consumer<HeapRegion, Arc<ManualClock>>;

/// A producer holding token 1 and a consumer holding token 2.
fn ends(region: &Arc<HeapRegion>, clock: &Arc<ManualClock>) -> (Prod, Cons) {
    (
        Producer::attach(Arc::clone(region), Arc::clone(clock), tok(1)).unwrap(),
        Consumer::attach(Arc::clone(region), Arc::clone(clock), tok(2)).unwrap(),
    )
}

/// The slot for `position`, computed here and not by the crate.
fn slot_base(spec: &Spec, position: u64) -> usize {
    HEADER_BYTES + (position % u64::from(spec.capacity())) as usize * spec.slot_bytes() as usize
}

const SLOT_STATE_AT: usize = 0;
const SLOT_SEQ_AT: usize = 8;
const SLOT_TIMESTAMP_AT: usize = 16;
const SLOT_LEN_AT: usize = 24;
const SLOT_PAYLOAD_AT: usize = 64;

// ---------------------------------------------------------------------------------------------------------------------
// Re-creation leaves nothing of the old ring behind
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn recreate_zeroes_every_counter_and_every_word_of_every_slot_header() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let clock = clock();
    let (mut p, mut c) = ends(&region, &clock);
    for i in 0..5u8 {
        p.try_push(&[i; 9]).unwrap();
    }
    // One corrupt slot, so the corrupt counter is not zero.
    region.store_u8(
        slot_base(&s, 0) + SLOT_STATE_AT,
        SlotState::Empty as u8,
        Ordering::SeqCst,
    );
    assert!(matches!(
        c.try_pop(&mut Vec::new()),
        Err(IpcError::Corrupt { .. })
    ));
    c.try_pop(&mut Vec::new()).unwrap();
    // Fill it, then be refused twice and drop once: the full-ring counters are not zero either.
    while p.try_push(b"fill").is_ok() {}
    assert_eq!(p.try_push(b"x"), Err(IpcError::WouldBlock));
    assert_eq!(p.push_or_drop(b"y", 1, || {}), Ok(Pushed::Dropped));
    for (name, offset) in [
        ("producer beat", OFF_PRODUCER_BEAT),
        ("would-block count", OFF_WOULD_BLOCK),
        ("dropped count", OFF_DROPPED),
        ("consumer beat", OFF_CONSUMER_BEAT),
        ("corrupt count", OFF_CORRUPT),
        ("head", OFF_HEAD),
        ("tail", OFF_TAIL),
    ] {
        assert_ne!(
            region.load_u64(offset, Ordering::SeqCst),
            0,
            "{name} is set before"
        );
    }
    // Every slot has something in every word of its header.
    for position in 0..8 {
        let base = slot_base(&s, position);
        assert_ne!(
            region.load_u64(base + SLOT_SEQ_AT, Ordering::SeqCst)
                + u64::from(region.load_u8(base, Ordering::SeqCst)),
            0
        );
        assert_ne!(
            region.load_u64(base + SLOT_TIMESTAMP_AT, Ordering::SeqCst),
            0,
            "timestamp {position}"
        );
        assert_ne!(
            region.load_u32(base + SLOT_LEN_AT, Ordering::SeqCst),
            0,
            "length {position}"
        );
    }
    std::mem::forget((p, c));

    assert_eq!(recreate(&*region, &s), Ok(2));

    for (name, offset) in [
        ("producer beat", OFF_PRODUCER_BEAT),
        ("would-block count", OFF_WOULD_BLOCK),
        ("dropped count", OFF_DROPPED),
        ("consumer beat", OFF_CONSUMER_BEAT),
        ("corrupt count", OFF_CORRUPT),
        ("head", OFF_HEAD),
        ("tail", OFF_TAIL),
        ("producer claim", OFF_PRODUCER_CLAIM),
        ("consumer claim", OFF_CONSUMER_CLAIM),
    ] {
        assert_eq!(
            region.load_u64(offset, Ordering::SeqCst),
            0,
            "{name} is zero after"
        );
    }
    for position in 0..8 {
        let base = slot_base(&s, position);
        assert_eq!(
            region.load_u8(base + SLOT_STATE_AT, Ordering::SeqCst),
            SlotState::Empty as u8
        );
        assert_eq!(
            region.load_u64(base + SLOT_SEQ_AT, Ordering::SeqCst),
            0,
            "sequence {position}"
        );
        assert_eq!(
            region.load_u64(base + SLOT_TIMESTAMP_AT, Ordering::SeqCst),
            0,
            "timestamp {position}"
        );
        assert_eq!(
            region.load_u32(base + SLOT_LEN_AT, Ordering::SeqCst),
            0,
            "length {position}"
        );
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// A ring that is not live
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn an_end_of_a_ring_that_is_not_live_says_so_before_it_does_anything() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let (mut p, mut c) = ends(&region, &clock());
    p.try_push(b"queued").unwrap();
    // `recreate` takes the ring out of service while it works: the state word is 0 (not live), 1 is live.
    region.store_u32(OFF_STATE, 0, Ordering::SeqCst);
    assert_eq!(p.try_push(b"x"), Err(IpcError::NotLive));
    assert_eq!(p.try_push_batch(&[b"x"]), Err(IpcError::NotLive));
    assert_eq!(c.try_pop(&mut Vec::new()), Err(IpcError::NotLive));
    assert_eq!(p.reattach(), Err(IpcError::NotLive));
    assert!(IpcError::NotLive.is_channel_dead());
    // Nothing was queued or taken while it was not live, and it works again when it is.
    region.store_u32(OFF_STATE, 1, Ordering::SeqCst);
    assert_eq!((p.position(), c.position()), (1, 0));
    let mut out = Vec::new();
    c.try_pop(&mut out).unwrap();
    assert_eq!(out, b"queued");
}

// ---------------------------------------------------------------------------------------------------------------------
// Attaching again after a re-creation
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn attaching_again_starts_the_counters_from_the_new_ring_not_the_old_one() {
    let s = spec(4, 128);
    let region = new_ring(&s);
    let (mut p, mut c) = ends(&region, &clock());
    for _ in 0..4 {
        p.try_push(b"x").unwrap();
    }
    assert_eq!(p.try_push(b"x"), Err(IpcError::WouldBlock));
    assert_eq!(p.push_or_drop(b"x", 1, || {}), Ok(Pushed::Dropped));
    region.store_u8(
        slot_base(&s, 0) + SLOT_STATE_AT,
        SlotState::Empty as u8,
        Ordering::SeqCst,
    );
    assert!(matches!(
        c.try_pop(&mut Vec::new()),
        Err(IpcError::Corrupt { .. })
    ));
    assert_eq!(
        (p.would_block_count(), p.dropped_count(), c.corrupt_count()),
        (2, 1, 1)
    );

    recreate(&*region, &s).unwrap();
    p.reattach().unwrap();
    c.reattach().unwrap();

    assert_eq!(
        (p.would_block_count(), p.dropped_count(), c.corrupt_count()),
        (0, 0, 0)
    );
    for _ in 0..4 {
        p.try_push(b"x").unwrap();
    }
    assert_eq!(p.try_push(b"x"), Err(IpcError::WouldBlock));
    assert_eq!(
        region.load_u64(OFF_WOULD_BLOCK, Ordering::SeqCst),
        1,
        "counted from zero, not from the old ring's two"
    );
    region.store_u8(
        slot_base(&s, 0) + SLOT_STATE_AT,
        SlotState::Empty as u8,
        Ordering::SeqCst,
    );
    assert!(matches!(
        c.try_pop(&mut Vec::new()),
        Err(IpcError::Corrupt { .. })
    ));
    assert_eq!(region.load_u64(OFF_CORRUPT, Ordering::SeqCst), 1);
}

#[test]
fn attaching_again_takes_the_end_of_the_new_ring_and_keeps_others_out() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let clock = clock();
    let (mut p, mut c) = ends(&region, &clock);
    recreate(&*region, &s).unwrap();
    assert_eq!(
        region.load_u64(OFF_PRODUCER_CLAIM, Ordering::SeqCst),
        0,
        "the new ring has no holder yet"
    );
    p.reattach().unwrap();
    assert_eq!(region.load_u64(OFF_PRODUCER_CLAIM, Ordering::SeqCst), 1);
    assert_eq!(
        Producer::attach(Arc::clone(&region), Arc::clone(&clock), tok(9)).unwrap_err(),
        IpcError::RoleTaken(Role::Producer)
    );
    c.reattach().unwrap();
    assert_eq!(region.load_u64(OFF_CONSUMER_CLAIM, Ordering::SeqCst), 2);
    assert_eq!(
        Consumer::attach(Arc::clone(&region), Arc::clone(&clock), tok(9)).unwrap_err(),
        IpcError::RoleTaken(Role::Consumer)
    );
}

#[test]
fn a_ring_re_created_at_another_size_is_not_attached_to_again() {
    let small = spec(8, 128);
    let big = spec(16, 128);
    // The memory is big enough for either; the ring starts out small and is re-created big.
    let region = Arc::new(HeapRegion::new(big.section_bytes()));
    create(&*region, &small).unwrap();
    let (mut p, mut c) = ends(&region, &clock());
    assert_eq!(recreate(&*region, &big), Ok(2));
    assert!(matches!(p.reattach(), Err(IpcError::BadSection(_))));
    assert!(matches!(c.reattach(), Err(IpcError::BadSection(_))));
    // Both stay on the old generation: still refused, still not holding the new ring.
    assert!(matches!(
        p.try_push(b"x"),
        Err(IpcError::StaleGeneration {
            attached: 1,
            current: 2
        })
    ));
    assert_eq!(region.load_u64(OFF_PRODUCER_CLAIM, Ordering::SeqCst), 0);
    assert_eq!(region.load_u64(OFF_CONSUMER_CLAIM, Ordering::SeqCst), 0);
}

// ---------------------------------------------------------------------------------------------------------------------
// Giving an end back (consumer; the producer's are in ring.rs)
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn a_consumer_never_releases_a_claim_that_is_not_its_own() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let clock = clock();
    // The old holder is presumed dead and someone takes over with another token; then the old handle is dropped.
    let first = Consumer::attach(Arc::clone(&region), Arc::clone(&clock), tok(5)).unwrap();
    let second = Consumer::take_over(Arc::clone(&region), Arc::clone(&clock), tok(6)).unwrap();
    drop(first);
    assert_eq!(region.load_u64(OFF_CONSUMER_CLAIM, Ordering::SeqCst), 6);
    drop(second);
    assert_eq!(region.load_u64(OFF_CONSUMER_CLAIM, Ordering::SeqCst), 0);
}

#[test]
fn an_old_consumer_dropped_after_the_same_process_attached_again_keeps_the_new_claim() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let clock = clock();
    let old = Consumer::attach(Arc::clone(&region), Arc::clone(&clock), tok(7)).unwrap();
    recreate(&*region, &s).unwrap();
    let new = Consumer::attach(Arc::clone(&region), Arc::clone(&clock), tok(7)).unwrap();
    drop(old);
    assert_eq!(region.load_u64(OFF_CONSUMER_CLAIM, Ordering::SeqCst), 7);
    assert_eq!(
        Consumer::attach(Arc::clone(&region), Arc::clone(&clock), tok(8)).unwrap_err(),
        IpcError::RoleTaken(Role::Consumer)
    );
    drop(new);
    assert_eq!(region.load_u64(OFF_CONSUMER_CLAIM, Ordering::SeqCst), 0);
}

// ---------------------------------------------------------------------------------------------------------------------
// Smaller behaviours
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn try_pop_replaces_what_the_buffer_held() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let (mut p, mut c) = ends(&region, &clock());
    p.try_push(b"abc").unwrap();
    let mut out = vec![9u8; 5];
    c.try_pop(&mut out).unwrap();
    assert_eq!(out, b"abc");
    // Nothing queued: an error, and the buffer is left as it was.
    assert_eq!(c.try_pop(&mut out), Err(IpcError::Empty));
    assert_eq!(out, b"abc");
}

#[test]
fn a_batch_stamps_the_producer_heartbeat_with_its_reading() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let clock = clock();
    let (mut p, _c) = ends(&region, &clock);
    assert_eq!(region.load_u64(OFF_PRODUCER_BEAT, Ordering::SeqCst), 0);
    clock.set(8_000);
    p.try_push_batch(&[b"a", b"b"]).unwrap();
    assert_eq!(region.load_u64(OFF_PRODUCER_BEAT, Ordering::SeqCst), 8_000);
}

#[test]
fn push_or_drop_with_no_attempts_asked_for_still_tries_once_and_sends_into_room() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let (mut p, mut c) = ends(&region, &clock());
    assert_eq!(
        p.push_or_drop(b"x", 0, || panic!("no pause before the first try")),
        Ok(Pushed::Sent)
    );
    assert_eq!(p.dropped_count(), 0);
    let mut out = Vec::new();
    c.try_pop(&mut out).unwrap();
    assert_eq!(out, b"x");
}

#[test]
fn a_producer_that_finds_more_queued_than_the_ring_holds_says_the_channel_is_broken() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let (mut p, mut c) = ends(&region, &clock());
    for _ in 0..8 {
        p.try_push(b"x").unwrap();
    }
    for _ in 0..3 {
        c.try_pop(&mut Vec::new()).unwrap();
    }
    for _ in 0..3 {
        p.try_push(b"x").unwrap();
    }
    assert_eq!(p.free_slots(), Ok(0));
    // The consumer's tail goes back to 0 (a lie in shared memory): 11 queued in a ring of 8 is not a full ring, it is a
    // ring that cannot be, and must not be taken for flow control.
    region.store_u64(OFF_TAIL, 0, Ordering::SeqCst);
    assert!(matches!(p.free_slots(), Err(IpcError::Broken(_))));
    assert!(matches!(p.try_push(b"x"), Err(IpcError::Broken(_))));
    assert_eq!(
        p.would_block_count(),
        0,
        "not counted as a full ring either"
    );
}

#[test]
fn the_next_timestamp_is_shown_only_for_a_slot_the_consumer_could_read() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let clock = clock();
    let (mut p, c) = ends(&region, &clock);
    assert_eq!(c.peek_timestamp(), None, "nothing queued");
    clock.set(5_000);
    p.try_push(b"a").unwrap();
    p.try_push(b"b").unwrap();
    assert_eq!(c.peek_timestamp(), Some(5_000));
    let base = slot_base(&s, 0);
    // A slot that is not full is not shown.
    for state in [SlotState::Writing, SlotState::Empty, SlotState::Free] {
        region.store_u8(base + SLOT_STATE_AT, state as u8, Ordering::SeqCst);
        assert_eq!(c.peek_timestamp(), None, "{state:?}");
    }
    region.store_u8(
        base + SLOT_STATE_AT,
        SlotState::Full as u8,
        Ordering::SeqCst,
    );
    assert_eq!(c.peek_timestamp(), Some(5_000));
    // Nor is one that carries another position's sequence.
    region.store_u64(base + SLOT_SEQ_AT, 99, Ordering::SeqCst);
    assert_eq!(c.peek_timestamp(), None);
    region.store_u64(base + SLOT_SEQ_AT, 0, Ordering::SeqCst);
    assert_eq!(c.peek_timestamp(), Some(5_000));
    // Nor anything at all when the positions are ones the protocol cannot produce, however good the slot looks.
    region.store_u64(OFF_HEAD, 100, Ordering::SeqCst);
    assert_eq!(c.peek_timestamp(), None);
    region.store_u64(OFF_HEAD, 2, Ordering::SeqCst);
    assert_eq!(c.peek_timestamp(), Some(5_000));
}

#[test]
fn health_reads_each_counter_from_its_own_word() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    region.store_u64(OFF_WOULD_BLOCK, 11, Ordering::SeqCst);
    region.store_u64(OFF_DROPPED, 22, Ordering::SeqCst);
    region.store_u64(OFF_CORRUPT, 33, Ordering::SeqCst);
    region.store_u64(OFF_PRODUCER_BEAT, 44, Ordering::SeqCst);
    region.store_u64(OFF_CONSUMER_BEAT, 55, Ordering::SeqCst);
    let seen = health(&*region, 100).unwrap();
    assert_eq!((seen.would_block, seen.dropped, seen.corrupt), (11, 22, 33));
    assert_eq!((seen.producer_beat_ns, seen.consumer_beat_ns), (44, 55));
    assert_eq!(
        (seen.producer_age_ns(), seen.consumer_age_ns()),
        (Some(56), Some(45))
    );
}

// ---------------------------------------------------------------------------------------------------------------------
// A region that lets the test act during a copy
// ---------------------------------------------------------------------------------------------------------------------

type Hook = Box<dyn FnOnce(&HeapRegion) + Send>;

/// A `HeapRegion` that runs a hook right after the next `copy_out` (so the test can be the producer overwriting the slot
/// while a reader has just copied it) and records what state the slot was in each time bytes were copied *in* (so the test
/// can see the order the producer writes a slot in).
struct Hooked {
    inner: HeapRegion,
    after_copy_out: Mutex<Option<Hook>>,
    state_at_copy_in: Mutex<Vec<u8>>,
}

impl Hooked {
    fn new(bytes: usize) -> Self {
        Self {
            inner: HeapRegion::new(bytes),
            after_copy_out: Mutex::new(None),
            state_at_copy_in: Mutex::new(Vec::new()),
        }
    }

    fn after_next_copy(&self, hook: impl FnOnce(&HeapRegion) + Send + 'static) {
        *self.after_copy_out.lock().unwrap() = Some(Box::new(hook));
    }
}

impl Region for Hooked {
    fn len(&self) -> usize {
        self.inner.len()
    }
    fn alignment(&self) -> usize {
        self.inner.alignment()
    }
    fn load_u8(&self, o: usize, order: Ordering) -> u8 {
        self.inner.load_u8(o, order)
    }
    fn store_u8(&self, o: usize, v: u8, order: Ordering) {
        self.inner.store_u8(o, v, order)
    }
    fn load_u32(&self, o: usize, order: Ordering) -> u32 {
        self.inner.load_u32(o, order)
    }
    fn store_u32(&self, o: usize, v: u32, order: Ordering) {
        self.inner.store_u32(o, v, order)
    }
    fn load_u64(&self, o: usize, order: Ordering) -> u64 {
        self.inner.load_u64(o, order)
    }
    fn store_u64(&self, o: usize, v: u64, order: Ordering) {
        self.inner.store_u64(o, v, order)
    }
    fn compare_exchange_u64(&self, o: usize, c: u64, n: u64) -> Result<u64, u64> {
        self.inner.compare_exchange_u64(o, c, n)
    }
    fn copy_in(&self, o: usize, d: &[u8]) {
        // Only payload copies into a slot (offset 64 into it) are of interest; the slot starts 64 bytes before.
        if o >= HEADER_BYTES + SLOT_PAYLOAD_AT {
            let state = self
                .inner
                .load_u8(o - SLOT_PAYLOAD_AT + SLOT_STATE_AT, Ordering::SeqCst);
            self.state_at_copy_in.lock().unwrap().push(state);
        }
        self.inner.copy_in(o, d)
    }
    fn copy_out(&self, o: usize, out: &mut [u8]) {
        self.inner.copy_out(o, out);
        let hook = self.after_copy_out.lock().unwrap().take();
        if let Some(hook) = hook {
            hook(&self.inner);
        }
    }
    fn with_bytes<R>(&self, o: usize, l: usize, f: impl FnOnce(&[u8]) -> R) -> R {
        self.inner.with_bytes(o, l, f)
    }
}

/// A ring of 8 slots with one message in position 0.
fn hooked_ring() -> (Arc<Hooked>, Spec) {
    let s = spec(8, 128);
    let region = Arc::new(Hooked::new(s.section_bytes()));
    create(&*region, &s).unwrap();
    let mut p = Producer::attach(Arc::clone(&region), clock(), tok(1)).unwrap();
    p.try_push(b"a whole message").unwrap();
    (region, s)
}

#[test]
fn peek_returns_a_slot_nothing_touched_while_it_was_copied() {
    let (region, _s) = hooked_ring();
    let seen = peek(&*region, 1).unwrap();
    assert_eq!((seen.slots.len(), seen.torn), (1, 0));
    assert_eq!(seen.slots[0].bytes, b"a whole message");
    // A hook that changes nothing is no reason to refuse the slot (the test would be vacuous if it were).
    let base = slot_base(&spec(8, 128), 0);
    region.after_next_copy(move |inner| {
        inner.store_u8(
            base + SLOT_STATE_AT,
            SlotState::Full as u8,
            Ordering::SeqCst,
        );
        inner.store_u64(base + SLOT_SEQ_AT, 0, Ordering::SeqCst);
    });
    let seen = peek(&*region, 1).unwrap();
    assert_eq!((seen.slots.len(), seen.torn), (1, 0));
}

#[test]
fn peek_drops_a_slot_the_producer_began_to_overwrite_during_the_copy() {
    // The producer's first act on a slot is to mark it `Writing`. A reader that copied bytes and then sees that mark must
    // not trust the bytes, even if the sequence has not changed yet: the sequence and the payload are stored after the mark
    // with no ordering between them, so a reader can see new payload and old sequence.
    let (region, s) = hooked_ring();
    let base = slot_base(&s, 0);
    region.after_next_copy(move |inner| {
        inner.store_u8(
            base + SLOT_STATE_AT,
            SlotState::Writing as u8,
            Ordering::SeqCst,
        );
    });
    let seen = peek(&*region, 1).unwrap();
    assert_eq!((seen.slots.len(), seen.torn), (0, 1));
}

#[test]
fn peek_drops_a_slot_that_carries_another_message_s_sequence_after_the_copy() {
    let (region, s) = hooked_ring();
    let base = slot_base(&s, 0);
    // The slot has been reused for the next lap (position 8) and is full again by the time it is looked at a second time.
    region.after_next_copy(move |inner| {
        inner.store_u64(base + SLOT_SEQ_AT, 8, Ordering::SeqCst);
    });
    let seen = peek(&*region, 1).unwrap();
    assert_eq!((seen.slots.len(), seen.torn), (0, 1));
}

#[test]
fn peek_does_not_mistake_the_consumer_releasing_a_slot_for_a_torn_one() {
    let (region, s) = hooked_ring();
    let base = slot_base(&s, 0);
    // A consumer that reads the message while it is being peeked at marks the slot `Free`; the bytes did not change.
    region.after_next_copy(move |inner| {
        inner.store_u8(
            base + SLOT_STATE_AT,
            SlotState::Free as u8,
            Ordering::SeqCst,
        );
    });
    let seen = peek(&*region, 1).unwrap();
    assert_eq!((seen.slots.len(), seen.torn), (1, 0));
    assert_eq!(seen.slots[0].bytes, b"a whole message");
}

#[test]
fn the_producer_marks_a_slot_writing_before_it_copies_into_it() {
    let s = spec(8, 128);
    let region = Arc::new(Hooked::new(s.section_bytes()));
    create(&*region, &s).unwrap();
    let mut p = Producer::attach(Arc::clone(&region), clock(), tok(1)).unwrap();
    p.try_push(b"one").unwrap();
    p.try_push_batch(&[b"two", b"three"]).unwrap();
    // The slot was `Writing` at the moment each payload went in, and is `Full` once the message is complete.
    assert_eq!(
        *region.state_at_copy_in.lock().unwrap(),
        vec![SlotState::Writing as u8; 3]
    );
    for position in 0..3 {
        assert_eq!(
            region.load_u8(slot_base(&s, position) + SLOT_STATE_AT, Ordering::SeqCst),
            SlotState::Full as u8
        );
    }
}
