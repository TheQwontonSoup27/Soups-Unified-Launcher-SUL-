//! Health, recovery and the dump, run against real rings (a `HeapRegion` with both ends attached), not against hand-built
//! `Health` values (the unit tests do those).

use core::num::NonZeroU64;
use core::sync::atomic::Ordering;
use std::sync::Arc;
use sul_ipc::layout::{OFF_CORRUPT, OFF_DROPPED, OFF_HEAD, OFF_TAIL, OFF_WOULD_BLOCK};
use sul_ipc::{
    Consumer, Content, DEGRADED_AFTER, HeapRegion, IpcCode, IpcError, Ledger, ManualClock,
    Producer, Recovery, Region, Spec, StreamName, Verdict, attach_info, create, dump, health,
    recover,
};
use sul_ipc_types::SlotState;

fn tok(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}

fn spec() -> Spec {
    Spec::new(StreamName::Control, 8, 128).unwrap()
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

/// The byte offset of the slot for `position`, computed here and not by the crate (as in `ring.rs`).
fn slot_at(spec: &Spec, position: u64) -> usize {
    sul_ipc::layout::HEADER_BYTES
        + (position % u64::from(spec.capacity())) as usize * spec.slot_bytes() as usize
}

fn words(region: &HeapRegion) -> Vec<u64> {
    (0..region.len() / 8)
        .map(|i| region.load_u64(i * 8, Ordering::SeqCst))
        .collect()
}

// ---------------------------------------------------------------------------------------------------------------------
// health
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn health_reports_a_real_ring_and_changes_nothing() {
    let s = spec();
    let region = new_ring(&s);
    let clock = Arc::new(ManualClock::new(1_000));
    let before_attach = health(&*region, 1_000).unwrap();
    assert!(!before_attach.producer_held && !before_attach.consumer_held);
    assert_eq!(before_attach.stream, StreamName::Control);
    assert_eq!(before_attach.capacity, 8);
    assert_eq!(before_attach.generation, 1);
    assert_eq!(
        before_attach.verdict(0),
        Verdict::Healthy,
        "nobody holds an end: absent, not silent"
    );

    let (mut p, mut c) = ends(&region, &clock);
    clock.set(2_000);
    p.try_push(b"a").unwrap();
    p.try_push(b"b").unwrap();
    clock.set(3_000);
    c.try_pop(&mut Vec::new()).unwrap();

    let snapshot = words(&region);
    let seen = health(&*region, 3_500).unwrap();
    assert_eq!(words(&region), snapshot, "health wrote nothing");
    assert!(seen.producer_held && seen.consumer_held);
    assert_eq!((seen.head, seen.tail), (2, 1));
    assert_eq!(seen.backlog(), Some(1));
    assert_eq!(seen.producer_age_ns(), Some(1_500));
    assert_eq!(seen.consumer_age_ns(), Some(500));
    assert_eq!(seen.verdict(2_000), Verdict::Healthy);
    // Health took no end: both are still the holders'.
    drop((p, c));
    let gone = health(&*region, 4_000).unwrap();
    assert!(!gone.producer_held && !gone.consumer_held);
}

#[test]
fn an_end_that_stops_beating_is_silent_and_beating_again_clears_it() {
    let s = spec();
    let region = new_ring(&s);
    let clock = Arc::new(ManualClock::new(1_000));
    let (p, c) = ends(&region, &clock);
    p.beat();
    c.beat();
    assert_eq!(
        health(&*region, 1_400).unwrap().verdict(500),
        Verdict::Healthy
    );
    assert_eq!(
        health(&*region, 1_600).unwrap().verdict(500),
        Verdict::BothSilent
    );
    clock.set(1_550);
    c.beat();
    assert_eq!(
        health(&*region, 1_600).unwrap().verdict(500),
        Verdict::ProducerSilent
    );
    clock.set(1_590);
    p.beat();
    clock.set(1_700);
    c.beat();
    // The producer's beat is now 110 old, the consumer's 0.
    assert_eq!(
        health(&*region, 1_700).unwrap().verdict(500),
        Verdict::Healthy
    );
    assert_eq!(
        health(&*region, 2_300).unwrap().verdict(500),
        Verdict::BothSilent
    );
    // A silent end is not a dead channel: no code, that is for the caller to act on.
    assert_eq!(Verdict::BothSilent.code(), None);
}

#[test]
fn the_counters_in_the_ring_show_up_in_health() {
    let s = spec();
    let region = new_ring(&s);
    let (mut p, mut c) = ends(&region, &Arc::new(ManualClock::new(10)));
    for _ in 0..8 {
        p.try_push(b"x").unwrap();
    }
    assert_eq!(p.try_push(b"x"), Err(IpcError::WouldBlock));
    assert_eq!(p.try_push(b"x"), Err(IpcError::WouldBlock));
    assert_eq!(p.push_or_drop(b"x", 1, || {}), Ok(sul_ipc::Pushed::Dropped));
    // One corrupt slot, released and counted by the consumer.
    region.store_u8(slot_at(&s, 0), SlotState::Empty as u8, Ordering::SeqCst);
    assert!(matches!(
        c.try_pop(&mut Vec::new()),
        Err(IpcError::Corrupt { .. })
    ));
    let seen = health(&*region, 20).unwrap();
    // `push_or_drop`'s one attempt is a would-block too: three in all.
    assert_eq!((seen.would_block, seen.dropped, seen.corrupt), (3, 1, 1));
    assert_eq!(region.load_u64(OFF_WOULD_BLOCK, Ordering::Relaxed), 3);
    assert_eq!(region.load_u64(OFF_DROPPED, Ordering::Relaxed), 1);
    assert_eq!(region.load_u64(OFF_CORRUPT, Ordering::Relaxed), 1);
}

#[test]
fn health_of_memory_that_is_not_a_live_ring_is_an_error_not_a_verdict() {
    let s = spec();
    let blank = HeapRegion::new(s.section_bytes());
    assert_eq!(health(&blank, 0).unwrap_err(), IpcError::NotLive);
    assert!(matches!(
        health(&HeapRegion::new(64), 0),
        Err(IpcError::BadSection(_))
    ));
}

#[test]
fn positions_the_protocol_cannot_produce_are_a_broken_verdict_with_the_channel_dead_code() {
    let s = spec();
    let region = new_ring(&s);
    let (mut p, _c) = ends(&region, &Arc::new(ManualClock::new(1)));
    p.try_push(b"x").unwrap();
    region.store_u64(OFF_TAIL, 7, Ordering::SeqCst);
    let verdict = health(&*region, 2).unwrap().verdict(u64::MAX);
    assert!(matches!(verdict, Verdict::Broken(_)), "{verdict:?}");
    assert_eq!(verdict.code(), Some(IpcCode::ChannelDead));
    region.store_u64(OFF_TAIL, 0, Ordering::SeqCst);
    region.store_u64(OFF_HEAD, 100, Ordering::SeqCst);
    assert!(matches!(
        health(&*region, 2).unwrap().verdict(u64::MAX),
        Verdict::Broken(_)
    ));
}

// ---------------------------------------------------------------------------------------------------------------------
// recover (Ch. 12 Mode C)
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn a_dead_channel_is_re_created_the_ends_attach_again_and_the_last_message_is_replayed() {
    let s = spec();
    let region = new_ring(&s);
    let clock = Arc::new(ManualClock::new(1_000));
    let mut p = Producer::attach(Arc::clone(&region), Arc::clone(&clock), tok(1))
        .unwrap()
        .retain_last();
    let mut c = Consumer::attach(Arc::clone(&region), Arc::clone(&clock), tok(2)).unwrap();
    p.try_push(b"set-profile:combat").unwrap();
    p.try_push(b"set-profile:desktop").unwrap();
    c.try_pop(&mut Vec::new()).unwrap();

    // The channel dies.
    region.store_u64(OFF_TAIL, 99, Ordering::SeqCst);
    assert!(p.try_push(b"x").unwrap_err().is_channel_dead());
    assert!(
        health(&*region, 2_000)
            .unwrap()
            .verdict(u64::MAX)
            .code()
            .is_some()
    );

    // The supervisor re-creates it.
    let mut ledger = Ledger::new();
    assert_eq!(
        recover(&*region, &s, &mut ledger),
        Ok(Recovery::Recreated {
            generation: 2,
            deaths: 1
        })
    );
    // Both ends find out on their next call, attach again, and the last message is sent to the new ring.
    assert_eq!(
        p.try_push(b"x"),
        Err(IpcError::StaleGeneration {
            attached: 1,
            current: 2
        })
    );
    assert!(c.try_pop(&mut Vec::new()).unwrap_err().is_channel_dead());
    p.reattach().unwrap();
    c.reattach().unwrap();
    assert_eq!(p.replay_last(), Ok(true));
    let mut out = Vec::new();
    c.try_pop(&mut out).unwrap();
    assert_eq!(out, b"set-profile:desktop");
    assert_eq!(c.try_pop(&mut out), Err(IpcError::Empty));
    assert_eq!(
        health(&*region, 3_000).unwrap().verdict(u64::MAX),
        Verdict::Healthy
    );
}

#[test]
fn the_third_death_in_a_row_degrades_the_channel_and_leaves_the_ring_as_it_was() {
    assert_eq!(DEGRADED_AFTER, 3);
    let s = spec();
    let region = new_ring(&s);
    let mut ledger = Ledger::new();
    assert!(!ledger.is_degraded());
    for (n, generation) in [(1, 2), (2, 3)] {
        assert_eq!(
            recover(&*region, &s, &mut ledger),
            Ok(Recovery::Recreated {
                generation,
                deaths: n
            })
        );
    }
    // It dies a third time.
    region.store_u64(OFF_HEAD, 1_000, Ordering::SeqCst);
    assert_eq!(
        recover(&*region, &s, &mut ledger),
        Ok(Recovery::Degraded { deaths: 3 })
    );
    assert!(ledger.is_degraded());
    assert_eq!(
        attach_info(&*region).unwrap().generation,
        3,
        "not re-created again"
    );
    assert!(
        matches!(
            health(&*region, 1).unwrap().verdict(u64::MAX),
            Verdict::Broken(_)
        ),
        "left exactly as it was"
    );
    // Further deaths stay degraded and never overflow the count.
    assert_eq!(
        recover(&*region, &s, &mut ledger),
        Ok(Recovery::Degraded { deaths: 4 })
    );
    // A healthy spell (or a person clearing it) ends the run.
    ledger.healthy();
    assert_eq!(ledger.deaths(), 0);
    assert_eq!(
        recover(&*region, &s, &mut ledger),
        Ok(Recovery::Recreated {
            generation: 4,
            deaths: 1
        })
    );
    assert_eq!(
        health(&*region, 1).unwrap().verdict(u64::MAX),
        Verdict::Healthy
    );
}

#[test]
fn a_healthy_spell_in_between_means_deaths_are_not_in_a_row() {
    let s = spec();
    let region = new_ring(&s);
    let mut ledger = Ledger::new();
    for round in 0..10u64 {
        let got = recover(&*region, &s, &mut ledger).unwrap();
        assert_eq!(
            got,
            Recovery::Recreated {
                generation: round + 2,
                deaths: 1
            }
        );
        ledger.healthy();
    }
}

#[test]
fn a_re_creation_that_cannot_be_done_is_an_error_and_the_death_still_counts() {
    let s = spec();
    let region = new_ring(&s);
    let bigger = Spec::new(StreamName::Control, 64, 128).unwrap();
    let mut ledger = Ledger::new();
    assert!(matches!(
        recover(&*region, &bigger, &mut ledger),
        Err(IpcError::BadSection(_))
    ));
    assert_eq!(ledger.deaths(), 1);
    assert_eq!(
        attach_info(&*region).unwrap().generation,
        1,
        "the ring was not touched"
    );
}

// ---------------------------------------------------------------------------------------------------------------------
// dump
// ---------------------------------------------------------------------------------------------------------------------

fn lines(text: &str) -> Vec<serde_json::Value> {
    text.lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}: {line}")))
        .collect()
}

fn kind_of(bytes: &[u8]) -> Option<String> {
    bytes
        .starts_with(b"cmd")
        .then(|| "cmd \"quoted\"\nsecond line\t\\".to_owned())
}

#[test]
fn the_dump_is_one_json_object_per_line_and_hides_content_by_default() {
    let s = spec();
    let region = new_ring(&s);
    let clock = Arc::new(ManualClock::new(5_000));
    let (mut p, mut c) = ends(&region, &clock);
    p.try_push(b"cmd-secret-one").unwrap();
    clock.set(6_000);
    p.try_push(b"other").unwrap();
    p.try_push(b"cmd-secret-two").unwrap();
    clock.set(6_500);
    c.try_pop(&mut Vec::new()).unwrap();

    let text = dump(&*region, 10, Content::Hidden, 7_000, kind_of).unwrap();
    assert!(text.ends_with('\n'));
    assert!(
        !text.contains("secret"),
        "content is not in the output: {text}"
    );
    assert!(!text.contains("hex"));
    let rows = lines(&text);
    assert_eq!(rows.len(), 1 + 3);
    let header = &rows[0];
    assert_eq!(header["stream"], "control");
    assert_eq!(header["generation"], 1);
    assert_eq!(header["capacity"], 8);
    assert_eq!(
        (header["head"].as_u64(), header["tail"].as_u64()),
        (Some(3), Some(1))
    );
    assert_eq!(header["shown"], 3);
    assert_eq!(header["torn"], 0);
    assert_eq!(header["producer_held"], true);
    assert_eq!(header["producer_age_ns"], 1_000);
    assert_eq!(header["consumer_age_ns"], 500);
    // Messages oldest first, with state, length and the caller's kind.
    assert_eq!(rows[1]["position"], 0);
    assert_eq!(rows[1]["state"], "free");
    assert_eq!(rows[1]["len"], 14);
    assert_eq!(rows[1]["timestamp_ns"], 5_000);
    assert_eq!(
        rows[1]["kind"], "cmd \"quoted\"\nsecond line\t\\",
        "escaping survives a round trip"
    );
    assert_eq!(rows[2]["kind"], serde_json::Value::Null);
    assert_eq!(rows[2]["state"], "full");
    assert_eq!(rows[3]["position"], 2);
}

#[test]
fn hex_content_is_opt_in_and_cut_at_the_limit_and_says_so() {
    let s = spec();
    let region = new_ring(&s);
    let (mut p, _c) = ends(&region, &Arc::new(ManualClock::new(1)));
    p.try_push(b"abcdefgh").unwrap();
    p.try_push(b"ab").unwrap();
    p.try_push(&[]).unwrap();
    let text = dump(&*region, 10, Content::Hex { max_bytes: 4 }, 2, |_| None).unwrap();
    let rows = lines(&text);
    assert_eq!(rows[1]["hex"], "61626364");
    assert_eq!(rows[1]["hex_truncated"], true);
    assert_eq!(
        rows[1]["len"], 8,
        "the length is the whole message's, not the cut"
    );
    assert_eq!(rows[2]["hex"], "6162");
    assert!(rows[2].get("hex_truncated").is_none());
    assert_eq!(rows[3]["hex"], "");
    let none = dump(&*region, 10, Content::Hex { max_bytes: 0 }, 2, |_| None).unwrap();
    assert_eq!(lines(&none)[1]["hex"], "");
    assert_eq!(lines(&none)[1]["hex_truncated"], true);
}

#[test]
fn the_dump_counts_slots_it_could_not_show_and_shows_only_the_newest() {
    let s = spec();
    let region = new_ring(&s);
    let (mut p, _c) = ends(&region, &Arc::new(ManualClock::new(1)));
    for i in 0..6u8 {
        p.try_push(&[i]).unwrap();
    }
    region.store_u8(slot_at(&s, 4), SlotState::Writing as u8, Ordering::SeqCst);
    let rows = lines(&dump(&*region, 3, Content::Hidden, 2, |_| None).unwrap());
    assert_eq!(rows[0]["torn"], 1);
    assert_eq!(rows[0]["shown"], 2);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[1]["position"], 3);
    assert_eq!(rows[2]["position"], 5);
    let header_only = lines(&dump(&*region, 0, Content::Hidden, 2, |_| None).unwrap());
    assert_eq!(header_only.len(), 1);
}

#[test]
fn the_dump_refuses_memory_that_is_not_a_ring_and_a_ring_that_is_broken() {
    let s = spec();
    let blank = HeapRegion::new(s.section_bytes());
    assert_eq!(
        dump(&blank, 5, Content::Hidden, 0, |_| None).unwrap_err(),
        IpcError::NotLive
    );
    let region = new_ring(&s);
    region.store_u64(OFF_TAIL, 50, Ordering::SeqCst);
    assert!(matches!(
        dump(&*region, 5, Content::Hidden, 0, |_| None),
        Err(IpcError::Broken(_))
    ));
}
