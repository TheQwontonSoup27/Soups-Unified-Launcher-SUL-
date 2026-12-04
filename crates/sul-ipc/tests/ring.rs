//! The ring protocol, over a `HeapRegion`: everything a producer, a consumer and a hostile neighbour can do to a ring.
//!
//! The protocol is written against the `Region` trait, so these tests run the real code over real atomics and real threads;
//! only the mapping of a Windows section is missing (the adapter). Offsets are computed here from `sul_ipc::layout`'s
//! constants and the slot arithmetic is written out again, so a mistake in the crate's own offset function would show.

use core::num::NonZeroU64;
use core::sync::atomic::Ordering;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use sul_ipc::layout::{
    BLOCK, HEADER_BYTES, OFF_CAPACITY, OFF_CONSUMER_CLAIM, OFF_GENERATION, OFF_HEAD, OFF_MAGIC,
    OFF_PRODUCER_CLAIM, OFF_SLOT_BYTES, OFF_STATE, OFF_TAIL, OFF_VERSION_STREAM,
};
use sul_ipc::{
    Consumer, HeapRegion, IpcCode, IpcError, ManualClock, ProcessClock, Producer, Pushed, Region,
    Role, Spec, StreamName, attach_info, create, peek, recreate,
};
use sul_ipc_types::{SLOT_HEADER_BYTES, SlotState};

fn tok(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}

fn spec(capacity: u32, slot_bytes: u32) -> Spec {
    Spec::new(StreamName::Telemetry, capacity, slot_bytes).unwrap()
}

fn new_ring(spec: &Spec) -> Arc<HeapRegion> {
    let region = Arc::new(HeapRegion::new(spec.section_bytes()));
    assert_eq!(create(&*region, spec), Ok(1));
    region
}

type Prod = Producer<HeapRegion, Arc<ManualClock>>;
type Cons = Consumer<HeapRegion, Arc<ManualClock>>;

fn ends(region: &Arc<HeapRegion>, clock: &Arc<ManualClock>) -> (Prod, Cons) {
    (
        Producer::attach(Arc::clone(region), Arc::clone(clock), tok(1)).unwrap(),
        Consumer::attach(Arc::clone(region), Arc::clone(clock), tok(2)).unwrap(),
    )
}

fn clock() -> Arc<ManualClock> {
    Arc::new(ManualClock::new(1_000))
}

/// The byte offset of the slot for `position`, computed independently of the crate.
fn slot_base(spec: &Spec, position: u64) -> usize {
    HEADER_BYTES + (position % u64::from(spec.capacity())) as usize * spec.slot_bytes() as usize
}

const SLOT_STATE_AT: usize = 0;
const SLOT_SEQ_AT: usize = 8;
const SLOT_LEN_AT: usize = 24;

fn pop(consumer: &mut Cons) -> Result<Vec<u8>, IpcError> {
    let mut out = Vec::new();
    consumer.try_pop(&mut out).map(|()| out)
}

fn message(i: u64) -> Vec<u8> {
    let mut bytes = i.to_le_bytes().to_vec();
    bytes.extend((0..(i % 40) as u8).map(|k| (i as u8).wrapping_add(k)));
    bytes
}

fn message_ok(bytes: &[u8]) -> Option<u64> {
    let counter = u64::from_le_bytes(bytes.get(..8)?.try_into().ok()?);
    (bytes == message(counter).as_slice()).then_some(counter)
}

// ---------------------------------------------------------------------------------------------------------------------
// Making and attaching
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn a_fresh_region_is_not_a_ring_and_zero_is_not_live() {
    let s = spec(8, 256);
    let region = HeapRegion::new(s.section_bytes());
    assert_eq!(attach_info(&region), Err(IpcError::NotLive));
    assert_eq!(
        Producer::attach(Arc::new(region), clock(), tok(1)).unwrap_err(),
        IpcError::NotLive
    );
}

#[test]
fn create_sets_generation_one_and_refuses_a_second_host() {
    let s = spec(8, 256);
    let region = HeapRegion::new(s.section_bytes());
    assert_eq!(create(&region, &s), Ok(1));
    let info = attach_info(&region).unwrap();
    assert_eq!(info.spec, s);
    assert_eq!(info.generation, 1);
    assert!(matches!(create(&region, &s), Err(IpcError::BadSection(_))));
    assert_eq!(
        attach_info(&region).unwrap().generation,
        1,
        "the refused create changed nothing"
    );
}

#[test]
fn recreate_bumps_the_generation_empties_the_ring_and_clears_claims() {
    let s = spec(8, 256);
    let region = new_ring(&s);
    let clock = clock();
    {
        let (mut p, _c) = ends(&region, &clock);
        for i in 0..5 {
            p.try_push(&message(i)).unwrap();
        }
        assert_eq!(region.load_u64(OFF_HEAD, Ordering::Acquire), 5);
        std::mem::forget(p); // a crash: the claim stays
    }
    assert_ne!(region.load_u64(OFF_PRODUCER_CLAIM, Ordering::Acquire), 0);
    assert_eq!(recreate(&*region, &s), Ok(2));
    assert_eq!(region.load_u64(OFF_HEAD, Ordering::Acquire), 0);
    assert_eq!(region.load_u64(OFF_TAIL, Ordering::Acquire), 0);
    assert_eq!(region.load_u64(OFF_PRODUCER_CLAIM, Ordering::Acquire), 0);
    assert_eq!(region.load_u64(OFF_CONSUMER_CLAIM, Ordering::Acquire), 0);
    for position in 0..8 {
        let base = slot_base(&s, position);
        assert_eq!(
            region.load_u8(base + SLOT_STATE_AT, Ordering::Relaxed),
            SlotState::Empty as u8
        );
        assert_eq!(region.load_u64(base + SLOT_SEQ_AT, Ordering::Relaxed), 0);
    }
    let (mut p, mut c) = ends(&region, &clock);
    assert_eq!(c.try_pop_with(|_| ()), Err(IpcError::Empty));
    p.try_push(b"new").unwrap();
    assert_eq!(pop(&mut c).unwrap(), b"new");
}

#[test]
fn the_generation_only_goes_up_even_when_the_header_is_garbage() {
    let s = spec(8, 256);
    let region = new_ring(&s);
    region.store_u32(OFF_MAGIC, 0xdead_beef, Ordering::SeqCst);
    region.store_u32(OFF_STATE, 7, Ordering::SeqCst);
    assert_eq!(recreate(&*region, &s), Ok(2));
    assert!(attach_info(&*region).is_ok());
    region.store_u64(OFF_GENERATION, u64::MAX, Ordering::SeqCst);
    assert!(matches!(
        recreate(&*region, &s),
        Err(IpcError::BadSection(_))
    ));
}

#[test]
fn attach_refuses_every_header_it_cannot_trust() {
    let s = spec(8, 256);
    type Break = fn(&HeapRegion);
    let cases: [(&str, Break); 8] = [
        ("magic", |r| r.store_u32(OFF_MAGIC, 1, Ordering::SeqCst)),
        ("version", |r| {
            r.store_u32(OFF_VERSION_STREAM, 2, Ordering::SeqCst)
        }),
        ("reserved byte", |r| {
            let word = r.load_u32(OFF_VERSION_STREAM, Ordering::SeqCst);
            r.store_u32(OFF_VERSION_STREAM, word | (1 << 24), Ordering::SeqCst);
        }),
        ("unknown stream", |r| {
            let word = r.load_u32(OFF_VERSION_STREAM, Ordering::SeqCst);
            r.store_u32(OFF_VERSION_STREAM, word | (9 << 16), Ordering::SeqCst);
        }),
        ("capacity not a power of two", |r| {
            r.store_u32(OFF_CAPACITY, 6, Ordering::SeqCst)
        }),
        ("capacity zero", |r| {
            r.store_u32(OFF_CAPACITY, 0, Ordering::SeqCst)
        }),
        ("slot too small", |r| {
            r.store_u32(OFF_SLOT_BYTES, 64, Ordering::SeqCst)
        }),
        ("capacity bigger than the region", |r| {
            r.store_u32(OFF_CAPACITY, 1 << 20, Ordering::SeqCst)
        }),
    ];
    for (name, break_it) in cases {
        let region = new_ring(&s);
        break_it(&region);
        let result = attach_info(&*region);
        assert!(
            matches!(result, Err(IpcError::BadSection(_))),
            "{name}: {result:?}"
        );
        assert_eq!(result.unwrap_err().code(), Some(IpcCode::ChannelDead));
    }
}

#[test]
fn a_region_that_is_too_small_or_misaligned_is_refused() {
    let s = spec(8, 256);
    let small = HeapRegion::new(s.section_bytes() - 128);
    assert!(matches!(create(&small, &s), Err(IpcError::BadSection(_))));
    // A header that fits but whose geometry does not.
    let region = new_ring(&s);
    let tiny = HeapRegion::new(HEADER_BYTES);
    for offset in (0..HEADER_BYTES).step_by(8) {
        tiny.store_u64(
            offset,
            region.load_u64(offset, Ordering::SeqCst),
            Ordering::SeqCst,
        );
    }
    assert!(matches!(attach_info(&tiny), Err(IpcError::BadSection(_))));
    assert!(matches!(
        attach_info(&HeapRegion::new(64)),
        Err(IpcError::BadSection(_))
    ));

    struct Misaligned(HeapRegion);
    impl Region for Misaligned {
        fn len(&self) -> usize {
            self.0.len()
        }
        fn alignment(&self) -> usize {
            64
        }
        fn load_u8(&self, o: usize, order: Ordering) -> u8 {
            self.0.load_u8(o, order)
        }
        fn store_u8(&self, o: usize, v: u8, order: Ordering) {
            self.0.store_u8(o, v, order)
        }
        fn load_u32(&self, o: usize, order: Ordering) -> u32 {
            self.0.load_u32(o, order)
        }
        fn store_u32(&self, o: usize, v: u32, order: Ordering) {
            self.0.store_u32(o, v, order)
        }
        fn load_u64(&self, o: usize, order: Ordering) -> u64 {
            self.0.load_u64(o, order)
        }
        fn store_u64(&self, o: usize, v: u64, order: Ordering) {
            self.0.store_u64(o, v, order)
        }
        fn compare_exchange_u64(&self, o: usize, c: u64, n: u64) -> Result<u64, u64> {
            self.0.compare_exchange_u64(o, c, n)
        }
        fn copy_in(&self, o: usize, d: &[u8]) {
            self.0.copy_in(o, d)
        }
        fn copy_out(&self, o: usize, out: &mut [u8]) {
            self.0.copy_out(o, out)
        }
        fn with_bytes<R>(&self, o: usize, l: usize, f: impl FnOnce(&[u8]) -> R) -> R {
            self.0.with_bytes(o, l, f)
        }
    }
    let misaligned = Misaligned(HeapRegion::new(s.section_bytes()));
    assert!(matches!(
        create(&misaligned, &s),
        Err(IpcError::BadSection(_))
    ));
}

// ---------------------------------------------------------------------------------------------------------------------
// Push and pop
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn messages_come_out_in_order_with_their_bytes() {
    let s = spec(16, 256);
    let region = new_ring(&s);
    let (mut p, mut c) = ends(&region, &clock());
    let sent: Vec<Vec<u8>> = (0..10).map(message).collect();
    for m in &sent {
        p.try_push(m).unwrap();
    }
    assert_eq!(c.backlog(), Ok(10));
    for m in &sent {
        assert_eq!(&pop(&mut c).unwrap(), m);
    }
    assert_eq!(c.try_pop_with(|_| ()), Err(IpcError::Empty));
    assert_eq!(p.position(), 10);
    assert_eq!(c.position(), 10);
}

#[test]
fn empty_and_largest_payloads_both_fit_and_one_more_does_not() {
    let s = spec(4, 256);
    assert_eq!(s.payload_capacity(), 256 - SLOT_HEADER_BYTES);
    let region = new_ring(&s);
    let (mut p, mut c) = ends(&region, &clock());
    p.try_push(&[]).unwrap();
    let full: Vec<u8> = (0..s.payload_capacity()).map(|i| i as u8).collect();
    p.try_push(&full).unwrap();
    assert_eq!(pop(&mut c).unwrap(), Vec::<u8>::new());
    assert_eq!(pop(&mut c).unwrap(), full);
    let too_big = vec![0u8; s.payload_capacity() + 1];
    assert_eq!(
        p.try_push(&too_big),
        Err(IpcError::Oversized {
            len: s.payload_capacity() + 1,
            max: s.payload_capacity()
        })
    );
    assert_eq!(p.position(), 2, "a refused message queues nothing");
    assert_eq!(c.backlog(), Ok(0));
}

#[test]
fn a_full_ring_says_would_block_and_keeps_what_it_holds() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let (mut p, mut c) = ends(&region, &clock());
    for i in 0..8 {
        p.try_push(&message(i)).unwrap();
    }
    assert_eq!(p.free_slots(), Ok(0));
    for _ in 0..3 {
        assert_eq!(p.try_push(b"x"), Err(IpcError::WouldBlock));
    }
    assert_eq!(p.would_block_count(), 3);
    assert_eq!(
        region.load_u64(sul_ipc::layout::OFF_WOULD_BLOCK, Ordering::Relaxed),
        3,
        "the count is in the ring, where other processes can see it"
    );
    for i in 0..8 {
        assert_eq!(
            message_ok(&pop(&mut c).unwrap()),
            Some(i),
            "nothing was overwritten"
        );
    }
    p.try_push(b"after").unwrap();
    assert_eq!(pop(&mut c).unwrap(), b"after");
    assert_eq!(
        IpcError::WouldBlock.code(),
        None,
        "flow control is not a fault"
    );
}

#[test]
fn many_laps_around_the_ring_keep_order_and_checks() {
    let s = spec(8, 256);
    let region = new_ring(&s);
    let (mut p, mut c) = ends(&region, &clock());
    let mut next_out = 0u64;
    let mut next_in = 0u64;
    // Pushes and pops in uneven bursts so the ring is sometimes empty, sometimes full.
    for round in 0u64..400 {
        for _ in 0..(round % 7 + 1) {
            if p.try_push(&message(next_in)).is_ok() {
                next_in += 1;
            }
        }
        for _ in 0..(round % 5 + 1) {
            match pop(&mut c) {
                Ok(bytes) => {
                    assert_eq!(message_ok(&bytes), Some(next_out));
                    next_out += 1;
                }
                Err(IpcError::Empty) => {}
                Err(other) => panic!("{other}"),
            }
        }
    }
    while let Ok(bytes) = pop(&mut c) {
        assert_eq!(message_ok(&bytes), Some(next_out));
        next_out += 1;
    }
    assert_eq!(next_out, next_in);
    assert!(
        next_in > 8 * 20,
        "went round the ring many times: {next_in}"
    );
}

#[test]
fn a_batch_is_all_or_nothing_and_visible_at_once() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let (mut p, mut c) = ends(&region, &clock());
    p.try_push_batch(&[]).unwrap();
    assert_eq!(p.position(), 0);
    p.try_push_batch(&[b"a", b"b", b"c"]).unwrap();
    assert_eq!(region.load_u64(OFF_HEAD, Ordering::Acquire), 3);
    // Five free, a batch of six does not fit: nothing of it is queued.
    let six: Vec<&[u8]> = vec![b"1", b"2", b"3", b"4", b"5", b"6"];
    assert_eq!(p.try_push_batch(&six), Err(IpcError::WouldBlock));
    assert_eq!(p.position(), 3);
    assert_eq!(p.would_block_count(), 1);
    // One member too big: nothing queued either.
    let big = vec![0u8; s.payload_capacity() + 1];
    assert!(matches!(
        p.try_push_batch(&[b"ok", &big]),
        Err(IpcError::Oversized { .. })
    ));
    assert_eq!(p.position(), 3);
    // Exactly the free space fits.
    let five: Vec<&[u8]> = vec![b"1", b"2", b"3", b"4", b"5"];
    p.try_push_batch(&five).unwrap();
    assert_eq!(p.free_slots(), Ok(0));
    let mut got = Vec::new();
    while let Ok(bytes) = pop(&mut c) {
        got.push(bytes);
    }
    let want: Vec<&[u8]> = [&b"a"[..], b"b", b"c", b"1", b"2", b"3", b"4", b"5"].to_vec();
    assert_eq!(got.iter().map(Vec::as_slice).collect::<Vec<_>>(), want);
}

#[test]
fn push_or_drop_retries_then_drops_and_counts_in_the_ring() {
    let s = spec(4, 128);
    let region = new_ring(&s);
    let (mut p, mut c) = ends(&region, &clock());
    assert_eq!(p.push_or_drop(b"1", 3, || {}), Ok(Pushed::Sent));
    for _ in 0..3 {
        p.try_push(b"x").unwrap();
    }
    // Full. Three attempts means two pauses, then a counted drop.
    let mut pauses = 0;
    assert_eq!(
        p.push_or_drop(b"lost", 3, || pauses += 1),
        Ok(Pushed::Dropped)
    );
    assert_eq!(pauses, 2);
    assert_eq!(p.dropped_count(), 1);
    assert_eq!(
        region.load_u64(sul_ipc::layout::OFF_DROPPED, Ordering::Relaxed),
        1
    );
    // Zero attempts still tries once.
    let mut pauses = 0;
    assert_eq!(
        p.push_or_drop(b"lost", 0, || pauses += 1),
        Ok(Pushed::Dropped)
    );
    assert_eq!(pauses, 0);
    assert_eq!(p.dropped_count(), 2);
    // A pause that makes room turns a retry into a send.
    let mut freed = false;
    let result = p.push_or_drop(b"late", 5, || {
        if !freed {
            pop(&mut c).unwrap();
            freed = true;
        }
    });
    assert_eq!(result, Ok(Pushed::Sent));
    assert_eq!(p.dropped_count(), 2);
    // An error that is not flow control comes straight back.
    let big = vec![0u8; s.payload_capacity() + 1];
    assert!(matches!(
        p.push_or_drop(&big, 5, || panic!("must not retry")),
        Err(IpcError::Oversized { .. })
    ));
}

// ---------------------------------------------------------------------------------------------------------------------
// Ends, claims, takeover
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn each_end_has_one_holder_until_it_is_dropped() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let clock = clock();
    let p = Producer::attach(Arc::clone(&region), Arc::clone(&clock), tok(10)).unwrap();
    assert_eq!(
        Producer::attach(Arc::clone(&region), Arc::clone(&clock), tok(11)).unwrap_err(),
        IpcError::RoleTaken(Role::Producer)
    );
    // The other end is separate.
    let c = Consumer::attach(Arc::clone(&region), Arc::clone(&clock), tok(12)).unwrap();
    assert_eq!(
        Consumer::attach(Arc::clone(&region), Arc::clone(&clock), tok(13)).unwrap_err(),
        IpcError::RoleTaken(Role::Consumer)
    );
    assert_eq!(region.load_u64(OFF_PRODUCER_CLAIM, Ordering::Acquire), 10);
    assert_eq!(region.load_u64(OFF_CONSUMER_CLAIM, Ordering::Acquire), 12);
    drop(p);
    assert_eq!(region.load_u64(OFF_PRODUCER_CLAIM, Ordering::Acquire), 0);
    Producer::attach(Arc::clone(&region), Arc::clone(&clock), tok(14)).unwrap();
    drop(c);
    assert_eq!(region.load_u64(OFF_CONSUMER_CLAIM, Ordering::Acquire), 0);
}

#[test]
fn an_end_never_releases_a_claim_that_is_not_its_own() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let clock = clock();
    let first = Producer::attach(Arc::clone(&region), Arc::clone(&clock), tok(5)).unwrap();
    // Someone takes over (the first holder is presumed dead) with a different token.
    let second = Producer::take_over(Arc::clone(&region), Arc::clone(&clock), tok(6)).unwrap();
    drop(first);
    assert_eq!(
        region.load_u64(OFF_PRODUCER_CLAIM, Ordering::Acquire),
        6,
        "the old holder's drop did not clear the new holder's claim"
    );
    drop(second);
    assert_eq!(region.load_u64(OFF_PRODUCER_CLAIM, Ordering::Acquire), 0);
}

#[test]
fn a_takeover_carries_on_from_the_ring_s_own_positions() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let clock = clock();
    let (mut p, mut c) = ends(&region, &clock);
    for i in 0..6 {
        p.try_push(&message(i)).unwrap();
    }
    for i in 0..2 {
        assert_eq!(message_ok(&pop(&mut c).unwrap()), Some(i));
    }
    // Both holders crash (no drop runs).
    std::mem::forget(p);
    std::mem::forget(c);
    assert!(matches!(
        Producer::attach(Arc::clone(&region), Arc::clone(&clock), tok(3)),
        Err(IpcError::RoleTaken(_))
    ));
    let mut p2 = Producer::take_over(Arc::clone(&region), Arc::clone(&clock), tok(3)).unwrap();
    let mut c2 = Consumer::take_over(Arc::clone(&region), Arc::clone(&clock), tok(4)).unwrap();
    assert_eq!(p2.position(), 6);
    assert_eq!(c2.position(), 2);
    p2.try_push(&message(6)).unwrap();
    for i in 2..7 {
        assert_eq!(
            message_ok(&pop(&mut c2).unwrap()),
            Some(i),
            "nothing lost, nothing repeated"
        );
    }
}

#[test]
fn a_producer_that_died_mid_write_leaves_nothing_visible() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let clock = clock();
    let (mut p, mut c) = ends(&region, &clock);
    p.try_push(&message(0)).unwrap();
    // The producer started writing position 1 (state `Writing`, sequence set, bytes half there) and died before it moved
    // `head`: exactly what is left in the ring after a crash inside `try_push`.
    let base = slot_base(&s, 1);
    region.store_u8(
        base + SLOT_STATE_AT,
        SlotState::Writing as u8,
        Ordering::Relaxed,
    );
    region.store_u64(base + SLOT_SEQ_AT, 1, Ordering::Relaxed);
    region.copy_in(base + SLOT_HEADER_BYTES, b"half a mess");
    std::mem::forget(p);
    assert_eq!(message_ok(&pop(&mut c).unwrap()), Some(0));
    assert_eq!(
        c.try_pop_with(|_| ()),
        Err(IpcError::Empty),
        "the half-written slot is beyond head"
    );
    // The replacement producer overwrites it and the consumer reads the new message.
    let mut p2 = Producer::take_over(Arc::clone(&region), Arc::clone(&clock), tok(9)).unwrap();
    p2.try_push(&message(1)).unwrap();
    assert_eq!(message_ok(&pop(&mut c).unwrap()), Some(1));
}

// ---------------------------------------------------------------------------------------------------------------------
// Re-creation and replay
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn endpoints_of_an_old_generation_are_refused_until_they_attach_again() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let clock = clock();
    let (mut p, mut c) = ends(&region, &clock);
    p.try_push(b"lost with the ring").unwrap();
    assert_eq!(recreate(&*region, &s), Ok(2));
    let stale = IpcError::StaleGeneration {
        attached: 1,
        current: 2,
    };
    assert_eq!(p.try_push(b"x"), Err(stale.clone()));
    assert_eq!(p.try_push_batch(&[b"x"]), Err(stale.clone()));
    assert_eq!(c.try_pop_with(|_| ()), Err(stale.clone()));
    assert_eq!(stale.code(), Some(IpcCode::ChannelDead));
    assert!(stale.is_channel_dead());
    p.reattach().unwrap();
    c.reattach().unwrap();
    assert_eq!((p.generation(), c.generation()), (2, 2));
    assert_eq!(
        c.try_pop_with(|_| ()),
        Err(IpcError::Empty),
        "the queued message went with the old ring"
    );
    p.try_push(b"fresh").unwrap();
    assert_eq!(pop(&mut c).unwrap(), b"fresh");
    // Attaching again when nothing was re-created does nothing.
    p.reattach().unwrap();
    c.reattach().unwrap();
}

#[test]
fn an_old_endpoint_dropped_after_a_new_one_attached_does_not_release_the_new_claim() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let clock = clock();
    let old = Producer::attach(Arc::clone(&region), Arc::clone(&clock), tok(7)).unwrap();
    recreate(&*region, &s).unwrap();
    // The same process (same token) attaches to the new ring, then the old handle is dropped.
    let new = Producer::attach(Arc::clone(&region), Arc::clone(&clock), tok(7)).unwrap();
    drop(old);
    assert_eq!(
        region.load_u64(OFF_PRODUCER_CLAIM, Ordering::Acquire),
        7,
        "the new producer keeps its end"
    );
    assert_eq!(
        Producer::attach(Arc::clone(&region), Arc::clone(&clock), tok(8)).unwrap_err(),
        IpcError::RoleTaken(Role::Producer)
    );
    drop(new);
}

#[test]
fn the_last_message_can_be_replayed_to_a_re_created_ring() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let clock = clock();
    let mut p = Producer::attach(Arc::clone(&region), Arc::clone(&clock), tok(1))
        .unwrap()
        .retain_last();
    let mut c = Consumer::attach(Arc::clone(&region), Arc::clone(&clock), tok(2)).unwrap();
    assert_eq!(p.last_message(), None);
    assert_eq!(p.replay_last(), Ok(false), "nothing sent yet");
    p.try_push(b"first").unwrap();
    p.try_push(b"set-profile:combat").unwrap();
    assert_eq!(p.last_message(), Some(&b"set-profile:combat"[..]));
    recreate(&*region, &s).unwrap();
    // Replaying on the stale generation fails and keeps the message.
    assert!(matches!(
        p.replay_last(),
        Err(IpcError::StaleGeneration { .. })
    ));
    assert_eq!(p.last_message(), Some(&b"set-profile:combat"[..]));
    p.reattach().unwrap();
    c.reattach().unwrap();
    assert_eq!(p.replay_last(), Ok(true));
    assert_eq!(pop(&mut c).unwrap(), b"set-profile:combat");
    assert_eq!(
        c.try_pop_with(|_| ()),
        Err(IpcError::Empty),
        "only the last one is replayed"
    );
    // And it can be replayed again.
    assert_eq!(p.replay_last(), Ok(true));
    // A batch keeps its last member.
    p.try_push_batch(&[b"a", b"b"]).unwrap();
    assert_eq!(p.last_message(), Some(&b"b"[..]));
}

#[test]
fn a_message_that_was_sent_empty_is_what_gets_replayed_and_nothing_sent_replays_nothing() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let clock = clock();
    let mut p = Producer::attach(Arc::clone(&region), Arc::clone(&clock), tok(1))
        .unwrap()
        .retain_last();
    let mut c = Consumer::attach(Arc::clone(&region), Arc::clone(&clock), tok(2)).unwrap();
    // Retaining is not a message: nothing is queued by asking for it, and nothing is replayed.
    assert_eq!(p.replay_last(), Ok(false));
    assert_eq!(c.try_pop_with(|_| ()), Err(IpcError::Empty));
    assert_eq!(p.position(), 0);
    // An empty message that really was sent is the last message, distinct from none.
    p.try_push(&[]).unwrap();
    assert_eq!(p.last_message(), Some(&[][..]));
    assert_eq!(pop(&mut c).unwrap(), Vec::<u8>::new());
    assert_eq!(p.replay_last(), Ok(true));
    assert_eq!(pop(&mut c).unwrap(), Vec::<u8>::new());
}

#[test]
fn a_failed_replay_keeps_the_message_for_the_next_try() {
    let s = spec(4, 128);
    let region = new_ring(&s);
    let clock = clock();
    let mut p = Producer::attach(Arc::clone(&region), Arc::clone(&clock), tok(1))
        .unwrap()
        .retain_last();
    let _c = Consumer::attach(Arc::clone(&region), Arc::clone(&clock), tok(2)).unwrap();
    for _ in 0..4 {
        p.try_push(b"cmd").unwrap();
    }
    // Full: the replay is refused, flow control and not a fault, and the message is still kept.
    assert_eq!(p.replay_last(), Err(IpcError::WouldBlock));
    assert_eq!(p.last_message(), Some(&b"cmd"[..]));
}

#[test]
fn a_producer_that_was_not_asked_to_retain_replays_nothing() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let (mut p, _c) = ends(&region, &clock());
    p.try_push(b"x").unwrap();
    assert_eq!(p.last_message(), None);
    assert_eq!(p.replay_last(), Ok(false));
}

// ---------------------------------------------------------------------------------------------------------------------
// A neighbour that lies: the memory is another process's
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn positions_the_protocol_cannot_produce_are_a_dead_channel_and_nothing_is_touched() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let clock = clock();
    let (mut p, mut c) = ends(&region, &clock);
    for i in 0..3 {
        p.try_push(&message(i)).unwrap();
    }

    // The consumer's tail is ahead of the producer's head.
    region.store_u64(OFF_TAIL, 9, Ordering::SeqCst);
    let error = p.try_push(b"x").unwrap_err();
    assert!(matches!(error, IpcError::Broken(_)), "{error:?}");
    assert_eq!(error.code(), Some(IpcCode::ChannelDead));
    assert!(matches!(p.free_slots(), Err(IpcError::Broken(_))));
    region.store_u64(OFF_TAIL, 0, Ordering::SeqCst);

    // The producer's head is more than a ring ahead of the tail.
    region.store_u64(OFF_HEAD, 3 + 9, Ordering::SeqCst);
    assert!(matches!(c.try_pop_with(|_| ()), Err(IpcError::Broken(_))));
    assert!(matches!(c.backlog(), Err(IpcError::Broken(_))));
    // The producer's head is behind the consumer's own position (one message has been read, so the position is 1; with
    // nothing read, a head of 0 would just be an empty ring).
    region.store_u64(OFF_HEAD, 3, Ordering::SeqCst);
    assert_eq!(message_ok(&pop(&mut c).unwrap()), Some(0));
    region.store_u64(OFF_HEAD, 0, Ordering::SeqCst);
    assert!(matches!(c.try_pop_with(|_| ()), Err(IpcError::Broken(_))));
    assert!(matches!(c.backlog(), Err(IpcError::Broken(_))));
    // Nothing was read and nothing was released.
    assert_eq!(c.position(), 1);
    assert_eq!(region.load_u64(OFF_TAIL, Ordering::SeqCst), 1);

    // Put it back and the ring still works: a lie in the positions did not damage the slots.
    region.store_u64(OFF_HEAD, 3, Ordering::SeqCst);
    for i in 1..3 {
        assert_eq!(message_ok(&pop(&mut c).unwrap()), Some(i));
    }
}

#[test]
fn a_bad_slot_is_released_and_reported_and_the_next_message_still_arrives() {
    let s = spec(8, 128);
    type SlotDamage = fn(&HeapRegion, usize);
    let cases: [(&str, SlotDamage); 5] = [
        ("state not full", |r, base| {
            r.store_u8(
                base + SLOT_STATE_AT,
                SlotState::Empty as u8,
                Ordering::SeqCst,
            )
        }),
        ("state is writing", |r, base| {
            r.store_u8(
                base + SLOT_STATE_AT,
                SlotState::Writing as u8,
                Ordering::SeqCst,
            )
        }),
        ("state is garbage", |r, base| {
            r.store_u8(base + SLOT_STATE_AT, 200, Ordering::SeqCst)
        }),
        ("sequence is wrong", |r, base| {
            r.store_u64(base + SLOT_SEQ_AT, 99, Ordering::SeqCst)
        }),
        ("length is past the slot", |r, base| {
            r.store_u32(base + SLOT_LEN_AT, u32::MAX, Ordering::SeqCst)
        }),
    ];
    for (name, damage) in cases {
        let region = new_ring(&s);
        let (mut p, mut c) = ends(&region, &clock());
        for i in 0..3 {
            p.try_push(&message(i)).unwrap();
        }
        damage(&region, slot_base(&s, 1));
        assert_eq!(message_ok(&pop(&mut c).unwrap()), Some(0), "{name}");
        let error = pop(&mut c).unwrap_err();
        assert!(
            matches!(error, IpcError::Corrupt { index: 1, .. }),
            "{name}: {error:?}"
        );
        assert_eq!(
            error.code(),
            None,
            "{name}: one bad slot is not a dead channel"
        );
        assert_eq!(c.corrupt_count(), 1, "{name}");
        assert_eq!(
            region.load_u64(sul_ipc::layout::OFF_CORRUPT, Ordering::Relaxed),
            1,
            "{name}: counted in the ring"
        );
        assert_eq!(
            message_ok(&pop(&mut c).unwrap()),
            Some(2),
            "{name}: the next message arrives"
        );
        assert_eq!(c.position(), 3, "{name}");
    }
}

#[test]
fn a_slot_length_just_past_the_payload_capacity_is_refused_and_exactly_it_is_fine() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let (mut p, mut c) = ends(&region, &clock());
    let full = vec![7u8; s.payload_capacity()];
    p.try_push(&full).unwrap();
    p.try_push(b"next").unwrap();
    assert_eq!(pop(&mut c).unwrap(), full);
    region.store_u32(
        slot_base(&s, 1) + SLOT_LEN_AT,
        s.payload_capacity() as u32 + 1,
        Ordering::SeqCst,
    );
    assert!(matches!(
        pop(&mut c),
        Err(IpcError::Corrupt { index: 1, .. })
    ));
}

/// A small deterministic generator so the hostile-memory test is the same on every run.
struct Xorshift(u64);
impl Xorshift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[test]
fn random_damage_to_the_ring_never_panics_and_never_loops() {
    let s = spec(8, 128);
    let mut rng = Xorshift(0x9e37_79b9_7f4a_7c15);
    let clock = clock();
    for round in 0..3000 {
        let region = new_ring(&s);
        let (mut p, mut c) = ends(&region, &clock);
        for i in 0..(rng.next() % 9) {
            let _ = p.try_push(&message(i));
        }
        // Damage one to three random words anywhere in the section (header, counters, slot headers, payloads).
        for _ in 0..(rng.next() % 3 + 1) {
            let offset = (rng.next() as usize % (s.section_bytes() / 8)) * 8;
            let value = match rng.next() % 4 {
                0 => 0,
                1 => u64::MAX,
                2 => rng.next() % 32,
                _ => rng.next(),
            };
            region.store_u64(offset, value, Ordering::SeqCst);
        }
        // Whatever the damage, every call comes back with a value, in bounded time.
        for _ in 0..24 {
            let _ = c.try_pop_with(|bytes| bytes.len());
            let _ = c.backlog();
            let _ = c.peek_timestamp();
            let _ = p.try_push(&message(round));
            let _ = p.try_push_batch(&[b"a", b"b"]);
            let _ = p.free_slots();
        }
        let _ = peek(&*region, 16);
        let _ = attach_info(&*region);
    }
}

#[test]
fn a_ring_damaged_beyond_use_is_made_new_by_recreate_and_works_again() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let clock = clock();
    let (mut p, mut c) = ends(&region, &clock);
    p.try_push(b"x").unwrap();
    for offset in (0..HEADER_BYTES).step_by(8) {
        if offset != OFF_GENERATION {
            region.store_u64(offset, 0xffff_ffff_ffff_ffff, Ordering::SeqCst);
        }
    }
    assert!(p.try_push(b"y").unwrap_err().is_channel_dead());
    assert!(c.try_pop_with(|_| ()).unwrap_err().is_channel_dead());
    assert_eq!(recreate(&*region, &s), Ok(2));
    p.reattach().unwrap();
    c.reattach().unwrap();
    p.try_push(b"z").unwrap();
    assert_eq!(pop(&mut c).unwrap(), b"z");
}

// ---------------------------------------------------------------------------------------------------------------------
// Heartbeats and timestamps
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn slots_carry_the_producer_s_timestamp_and_the_ends_stamp_their_heartbeats() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let clock = clock();
    let (mut p, mut c) = ends(&region, &clock);
    clock.set(5_000);
    p.try_push(b"a").unwrap();
    clock.set(6_000);
    p.try_push(b"b").unwrap();
    assert_eq!(c.peek_timestamp(), Some(5_000));
    clock.set(7_000);
    pop(&mut c).unwrap();
    assert_eq!(c.peek_timestamp(), Some(6_000));
    let beat_p = region.load_u64(sul_ipc::layout::OFF_PRODUCER_BEAT, Ordering::Relaxed);
    let beat_c = region.load_u64(sul_ipc::layout::OFF_CONSUMER_BEAT, Ordering::Relaxed);
    assert_eq!(beat_p, 6_000);
    assert_eq!(beat_c, 7_000);
    // A batch stamps all its messages with one reading.
    clock.set(8_000);
    p.try_push_batch(&[b"c", b"d"]).unwrap();
    pop(&mut c).unwrap();
    assert_eq!(c.peek_timestamp(), Some(8_000));
    // An idle end stamps without moving anything.
    clock.set(9_000);
    p.beat();
    c.beat();
    assert_eq!(
        region.load_u64(sul_ipc::layout::OFF_PRODUCER_BEAT, Ordering::Relaxed),
        9_000
    );
    assert_eq!(
        region.load_u64(sul_ipc::layout::OFF_CONSUMER_BEAT, Ordering::Relaxed),
        9_000
    );
    assert_eq!(p.position(), 4);
    // An empty ring or an invalid slot has no timestamp to show.
    while pop(&mut c).is_ok() {}
    assert_eq!(c.peek_timestamp(), None);
}

// ---------------------------------------------------------------------------------------------------------------------
// The non-consuming reader
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn peek_shows_the_newest_messages_oldest_first_without_taking_them() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let (mut p, mut c) = ends(&region, &clock());
    assert_eq!(peek(&*region, 5).unwrap().slots.len(), 0, "an empty ring");
    for i in 0..6 {
        p.try_push(&message(i)).unwrap();
    }
    for _ in 0..2 {
        pop(&mut c).unwrap();
    }
    let seen = peek(&*region, 4).unwrap();
    assert_eq!((seen.head, seen.tail, seen.torn), (6, 2, 0));
    let positions: Vec<u64> = seen.slots.iter().map(|slot| slot.position).collect();
    assert_eq!(positions, [2, 3, 4, 5]);
    for slot in &seen.slots {
        assert_eq!(message_ok(&slot.bytes), Some(slot.position));
        assert_eq!(slot.state, SlotState::Full, "not read yet");
    }
    // Messages already read are still there until their slot is reused, and say so.
    let seen = peek(&*region, 100).unwrap();
    assert_eq!(seen.slots.len(), 6, "clamped to what was ever sent");
    assert_eq!(seen.slots[0].state, SlotState::Free);
    assert_eq!(seen.slots[1].state, SlotState::Free);
    assert_eq!(seen.slots[2].state, SlotState::Full);
    // Nothing was consumed.
    assert_eq!(c.backlog(), Ok(4));
    assert_eq!(message_ok(&pop(&mut c).unwrap()), Some(2));
    assert_eq!(peek(&*region, 0).unwrap().slots.len(), 0);
}

#[test]
fn peek_never_reaches_further_back_than_the_ring_holds() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let (mut p, mut c) = ends(&region, &clock());
    for i in 0..30 {
        p.try_push(&message(i)).unwrap();
        if i >= 4 {
            pop(&mut c).unwrap();
        }
    }
    let seen = peek(&*region, 1000).unwrap();
    assert_eq!(seen.slots.len(), 8);
    assert_eq!(
        seen.torn, 0,
        "it did not even look at positions the ring has already overwritten"
    );
    assert_eq!(seen.slots[0].position, 22);
    for slot in &seen.slots {
        assert_eq!(message_ok(&slot.bytes), Some(slot.position));
    }
}

#[test]
fn peek_leaves_out_a_slot_that_is_not_a_consistent_message_and_counts_it() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let (mut p, _c) = ends(&region, &clock());
    for i in 0..4 {
        p.try_push(&message(i)).unwrap();
    }
    // Position 1 is being overwritten (state `Writing`), position 2 has the wrong sequence, position 3 a length past the slot.
    region.store_u8(
        slot_base(&s, 1) + SLOT_STATE_AT,
        SlotState::Writing as u8,
        Ordering::SeqCst,
    );
    region.store_u64(slot_base(&s, 2) + SLOT_SEQ_AT, 123, Ordering::SeqCst);
    region.store_u32(slot_base(&s, 3) + SLOT_LEN_AT, u32::MAX, Ordering::SeqCst);
    let seen = peek(&*region, 10).unwrap();
    assert_eq!(seen.torn, 3);
    assert_eq!(seen.slots.len(), 1);
    assert_eq!(seen.slots[0].position, 0);
}

#[test]
fn peek_refuses_a_ring_whose_positions_are_impossible() {
    let s = spec(8, 128);
    let region = new_ring(&s);
    let (mut p, _c) = ends(&region, &clock());
    p.try_push(b"x").unwrap();
    region.store_u64(OFF_TAIL, 5, Ordering::SeqCst);
    assert!(matches!(peek(&*region, 4), Err(IpcError::Broken(_))));
    region.store_u64(OFF_TAIL, 0, Ordering::SeqCst);
    region.store_u64(OFF_HEAD, 100, Ordering::SeqCst);
    assert!(matches!(peek(&*region, 4), Err(IpcError::Broken(_))));
    assert_eq!(
        peek(&HeapRegion::new(s.section_bytes()), 4).unwrap_err(),
        IpcError::NotLive
    );
}

// ---------------------------------------------------------------------------------------------------------------------
// Real threads
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn a_producer_thread_and_a_consumer_thread_lose_nothing_and_reorder_nothing() {
    // A small ring, so the producer is held up by the consumer constantly: every lap, every wrap, every full and empty
    // transition is exercised under contention.
    let s = spec(8, 256);
    let region = new_ring(&s);
    const N: u64 = 60_000;
    let producer = {
        let region = Arc::clone(&region);
        std::thread::spawn(move || {
            let mut p = Producer::attach(region, ProcessClock::new(), tok(1)).unwrap();
            for i in 0..N {
                let bytes = message(i);
                loop {
                    match p.try_push(&bytes) {
                        Ok(()) => break,
                        Err(IpcError::WouldBlock) => std::thread::yield_now(),
                        Err(other) => panic!("{other}"),
                    }
                }
            }
            p.would_block_count()
        })
    };
    let consumer = {
        let region = Arc::clone(&region);
        std::thread::spawn(move || {
            let mut c = Consumer::attach(region, ProcessClock::new(), tok(2)).unwrap();
            let mut expected = 0u64;
            while expected < N {
                match c.try_pop_with(message_ok) {
                    Ok(Some(counter)) => {
                        assert_eq!(counter, expected, "out of order or lost");
                        expected += 1;
                    }
                    Ok(None) => panic!("a message arrived with the wrong bytes at {expected}"),
                    Err(IpcError::Empty) => std::thread::yield_now(),
                    Err(other) => panic!("{other}"),
                }
            }
            c.corrupt_count()
        })
    };
    let blocked = producer.join().unwrap();
    let corrupt = consumer.join().unwrap();
    assert_eq!(corrupt, 0);
    assert!(
        blocked > 0,
        "the ring was full at least once, so the full path ran"
    );
}

#[test]
fn batches_from_a_thread_arrive_whole_and_in_order() {
    let s = spec(16, 128);
    let region = new_ring(&s);
    const BATCHES: u64 = 8_000;
    let producer = {
        let region = Arc::clone(&region);
        std::thread::spawn(move || {
            let mut p = Producer::attach(region, ProcessClock::new(), tok(1)).unwrap();
            let mut next = 0u64;
            while next < BATCHES * 3 {
                let group = [message(next), message(next + 1), message(next + 2)];
                let refs: Vec<&[u8]> = group.iter().map(Vec::as_slice).collect();
                match p.try_push_batch(&refs) {
                    Ok(()) => next += 3,
                    Err(IpcError::WouldBlock) => std::thread::yield_now(),
                    Err(other) => panic!("{other}"),
                }
            }
        })
    };
    let mut c = Consumer::attach(Arc::clone(&region), ProcessClock::new(), tok(2)).unwrap();
    let mut expected = 0u64;
    while expected < BATCHES * 3 {
        match c.try_pop_with(message_ok) {
            Ok(Some(counter)) => {
                assert_eq!(counter, expected);
                expected += 1;
            }
            Ok(None) => panic!("bad bytes at {expected}"),
            Err(IpcError::Empty) => std::thread::yield_now(),
            Err(other) => panic!("{other}"),
        }
    }
    producer.join().unwrap();
}

#[test]
fn a_reader_that_does_not_consume_never_returns_a_half_overwritten_message() {
    // The producer laps a tiny ring while a third thread peeks at it as fast as it can: every slot that comes back must be
    // a whole message from its own lap. The count of torn slots is not asserted (it depends on timing); that none is
    // returned wrong is.
    let s = spec(8, 256);
    let region = new_ring(&s);
    const N: u64 = 40_000;
    let done = Arc::new(AtomicBool::new(false));
    let peeker = {
        let region = Arc::clone(&region);
        let done = Arc::clone(&done);
        std::thread::spawn(move || {
            let mut looked = 0u64;
            let mut returned = 0u64;
            while !done.load(Ordering::Acquire) {
                let seen = match peek(&*region, 8) {
                    Ok(seen) => seen,
                    Err(other) => panic!("{other}"),
                };
                looked += 1;
                for slot in &seen.slots {
                    assert_eq!(
                        message_ok(&slot.bytes),
                        Some(slot.position),
                        "a torn or misplaced message at position {}",
                        slot.position
                    );
                    returned += 1;
                }
            }
            (looked, returned)
        })
    };
    let producer = {
        let region = Arc::clone(&region);
        std::thread::spawn(move || {
            let mut p = Producer::attach(region, ProcessClock::new(), tok(1)).unwrap();
            for i in 0..N {
                let bytes = message(i);
                while p.try_push(&bytes).is_err() {
                    std::thread::yield_now();
                }
            }
        })
    };
    let mut c = Consumer::attach(Arc::clone(&region), ProcessClock::new(), tok(2)).unwrap();
    let mut expected = 0u64;
    while expected < N {
        match c.try_pop_with(message_ok) {
            Ok(Some(counter)) => {
                assert_eq!(counter, expected);
                expected += 1;
            }
            Ok(None) => panic!("bad bytes"),
            Err(IpcError::Empty) => std::thread::yield_now(),
            Err(other) => panic!("{other}"),
        }
    }
    producer.join().unwrap();
    done.store(true, Ordering::Release);
    let (looked, returned) = peeker.join().unwrap();
    assert!(looked > 0);
    assert!(
        returned > 0,
        "the peeker saw some messages ({looked} looks)"
    );
}

// ---------------------------------------------------------------------------------------------------------------------
// A reader that holds neither end, while both ends move between every one of its loads
// ---------------------------------------------------------------------------------------------------------------------

use core::sync::atomic::AtomicU64;
use sul_ipc::{Verdict, health};

/// A region whose ring advances *legitimately* (the consumer reads some, the producer queues some, always inside the
/// protocol's bounds: `tail <= head <= tail + capacity`) just before each load of `head` or `tail`. That is every
/// interleaving of a third-party reader against the two ends, made deterministic.
struct Stepping {
    inner: HeapRegion,
    capacity: u64,
    rng: AtomicU64,
}

impl Stepping {
    fn next(&self) -> u64 {
        let mut x = self.rng.load(Ordering::Relaxed);
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng.store(x, Ordering::Relaxed);
        x
    }

    /// One legitimate advance of the ring: the consumer reads some, then the producer queues some.
    fn round(&self) {
        let head = self.inner.load_u64(OFF_HEAD, Ordering::SeqCst);
        let tail = self.inner.load_u64(OFF_TAIL, Ordering::SeqCst);
        // Sometimes the consumer catches up completely, sometimes the producer fills the ring: the extremes are where a
        // reader that reads the positions in the wrong order sees a ring that "cannot be".
        let pops = match self.next() % 4 {
            0 => 0,
            1 => head - tail,
            _ => self.next() % (head - tail + 1),
        };
        self.inner
            .store_u64(OFF_TAIL, tail + pops, Ordering::SeqCst);
        let tail = tail + pops;
        let room = tail + self.capacity - head;
        let pushes = match self.next() % 4 {
            0 => 0,
            1 => room,
            _ => self.next() % (room + 1),
        };
        self.inner
            .store_u64(OFF_HEAD, head + pushes, Ordering::SeqCst);
    }

    /// Between two of the reader's loads the ends can do any number of things; two rounds are enough to include the one that
    /// matters, the consumer reading what the producer queued *after* the reader's earlier load.
    fn step(&self) {
        self.round();
        self.round();
    }
}

impl Region for Stepping {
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
        if o == OFF_HEAD || o == OFF_TAIL {
            self.step();
        }
        self.inner.load_u64(o, order)
    }
    fn store_u64(&self, o: usize, v: u64, order: Ordering) {
        self.inner.store_u64(o, v, order)
    }
    fn compare_exchange_u64(&self, o: usize, c: u64, n: u64) -> Result<u64, u64> {
        self.inner.compare_exchange_u64(o, c, n)
    }
    fn copy_in(&self, o: usize, d: &[u8]) {
        self.inner.copy_in(o, d)
    }
    fn copy_out(&self, o: usize, out: &mut [u8]) {
        self.inner.copy_out(o, out)
    }
    fn with_bytes<R>(&self, o: usize, l: usize, f: impl FnOnce(&[u8]) -> R) -> R {
        self.inner.with_bytes(o, l, f)
    }
}

#[test]
fn peek_and_health_never_call_a_healthy_ring_dead_however_the_ends_move_between_their_reads() {
    for capacity in [1u32, 2, 8] {
        let s = spec(capacity, 128);
        let inner = HeapRegion::new(s.section_bytes());
        create(&inner, &s).unwrap();
        let region = Stepping {
            inner,
            capacity: u64::from(capacity),
            rng: AtomicU64::new(0x2545_f491_4f6c_dd1d ^ u64::from(capacity)),
        };
        for round in 0..20_000u32 {
            match peek(&region, 4) {
                Ok(seen) => {
                    assert!(seen.tail <= seen.head, "capacity {capacity}, round {round}");
                    assert!(seen.head - seen.tail <= u64::from(capacity));
                }
                Err(error) => panic!("capacity {capacity}, round {round}: peek says {error}"),
            }
            let seen = health(&region, 1).unwrap();
            assert_eq!(
                seen.verdict(u64::MAX),
                Verdict::Healthy,
                "capacity {capacity}, round {round}: head {} tail {}",
                seen.head,
                seen.tail
            );
            assert!(seen.backlog().is_some());
        }
    }
}

#[test]
fn block_size_is_what_the_layout_says() {
    // The tests above lean on these, and so does the protocol's false-sharing argument.
    assert_eq!(BLOCK, 128);
    assert_eq!(HEADER_BYTES, 384);
    assert_eq!(OFF_HEAD / BLOCK, 1);
    assert_eq!(OFF_TAIL / BLOCK, 2);
}
