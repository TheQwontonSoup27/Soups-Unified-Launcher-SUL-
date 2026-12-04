//! The ring and the frame layer together: `sul-wire` encodes a message, `sul-ipc` carries the bytes between processes, the
//! consumer validates them **in place** (no copy out of shared memory) and decodes.
//!
//! `sul-wire` does not use this ring yet (it pushes through `sul-ring`'s in-process one), so this test is where the two are
//! known to fit: that a slot's payload is aligned the way `rkyv` needs, that the largest message fits the capture ring, that
//! garbage in a slot is caught by the frame check and not by the ring, and that the standard topology's rings all work.

use core::num::NonZeroU64;
use std::sync::Arc;
use sul_ipc::{
    ChannelPlan, Consumer, HeapRegion, IpcError, ManualClock, OnFull, ProcessClock, Producer,
    Pushed, STANDARD, StreamName, create,
};
use sul_ipc_types::{FailureMode, IpcMessage, MAX_MESSAGE_BYTES, TelemetryMsg};
use sul_wire::{FRAME_ALIGN, WireError, decode_ipc, encode_ipc, validate_archived_ipc};

fn tok(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}

fn region_for(plan: &ChannelPlan) -> Arc<HeapRegion> {
    let spec = plan.spec().unwrap();
    let region = Arc::new(HeapRegion::new(spec.section_bytes()));
    assert_eq!(create(&*region, &spec), Ok(1));
    region
}

fn samples() -> Vec<IpcMessage> {
    vec![
        IpcMessage::Ping {
            seq: 1,
            timestamp_ns: 111,
        },
        IpcMessage::Pong {
            seq: 1,
            timestamp_ns: 222,
        },
        IpcMessage::TokenChunk {
            request_id: 9,
            seq: 3,
            is_final: true,
            utf8_bytes: "héllo, wörld ✓".as_bytes().to_vec(),
        },
        IpcMessage::Telemetry(TelemetryMsg {
            subsystem: "sul-core".into(),
            metric: "boot_us".into(),
            value_us: 1234,
            timestamp_ns: 5,
        }),
        IpcMessage::Tier1Event {
            event_id: "vault.disable_auth_factor".into(),
            approved: false,
        },
        IpcMessage::Error {
            code: "E_IPC_CHANNEL_DEAD".into(),
            mode: FailureMode::ModeC,
            detail: "channel recreated".into(),
        },
    ]
}

#[test]
fn every_message_kind_crosses_a_ring_and_is_validated_where_it_lies() {
    let plan = ChannelPlan::named("telemetry").unwrap();
    let region = region_for(plan);
    let mut producer = Producer::attach(Arc::clone(&region), ProcessClock::new(), tok(1)).unwrap();
    let mut consumer = Consumer::attach(Arc::clone(&region), ProcessClock::new(), tok(2)).unwrap();
    for message in samples() {
        let frame = encode_ipc(&message).unwrap();
        producer.try_push(&frame).unwrap();
        let decoded = consumer
            .try_pop_with(|bytes| {
                // In place: the bytes are the ring's own, aligned for the archive, and validated without a copy.
                assert_eq!(bytes.as_ptr() as usize % FRAME_ALIGN, 0);
                assert_eq!(
                    bytes.as_ptr() as usize % 64,
                    0,
                    "payloads start on a 64-byte boundary"
                );
                validate_archived_ipc(bytes).map(|_| ())?;
                decode_ipc(bytes)
            })
            .unwrap()
            .unwrap();
        assert_eq!(decoded, message);
    }
}

#[test]
fn every_standard_ring_carries_a_message_in_place_aligned() {
    for plan in &STANDARD {
        let region = region_for(plan);
        let mut producer =
            Producer::attach(Arc::clone(&region), ProcessClock::new(), tok(1)).unwrap();
        let mut consumer =
            Consumer::attach(Arc::clone(&region), ProcessClock::new(), tok(2)).unwrap();
        let message = &samples()[3];
        let frame = encode_ipc(message).unwrap();
        // Walk past several slots so odd and even slots (the capture ring's slots are 64 mod 128) are all checked.
        for _ in 0..5 {
            producer.try_push(&frame).unwrap();
            let decoded = consumer
                .try_pop_with(|bytes| {
                    assert_eq!(bytes.as_ptr() as usize % 64, 0, "{}", plan.name);
                    decode_ipc(bytes)
                })
                .unwrap()
                .unwrap();
            assert_eq!(&decoded, message, "{}", plan.name);
        }
    }
}

#[test]
fn the_largest_message_the_frame_layer_allows_fits_the_capture_ring_and_not_the_small_ones() {
    // Find the largest token chunk that still encodes (the limit is on the encoded length).
    let mut len = MAX_MESSAGE_BYTES;
    let (message, frame) = loop {
        let message = IpcMessage::TokenChunk {
            request_id: 1,
            seq: 0,
            is_final: false,
            utf8_bytes: vec![b'x'; len],
        };
        match encode_ipc(&message) {
            Ok(frame) => break (message, frame),
            Err(WireError::TooLarge { .. }) => len -= 16,
            Err(other) => panic!("{other}"),
        }
    };
    assert!(frame.len() > MAX_MESSAGE_BYTES - 128 && frame.len() <= MAX_MESSAGE_BYTES);

    let capture = ChannelPlan::named("capture").unwrap();
    let region = region_for(capture);
    let mut producer = Producer::attach(Arc::clone(&region), ProcessClock::new(), tok(1)).unwrap();
    let mut consumer = Consumer::attach(Arc::clone(&region), ProcessClock::new(), tok(2)).unwrap();
    producer.try_push(&frame).unwrap();
    let decoded = consumer.try_pop_with(decode_ipc).unwrap().unwrap();
    assert_eq!(decoded, message);

    // The same frame does not fit a telemetry slot: refused up front, nothing queued.
    let small = region_for(ChannelPlan::named("telemetry").unwrap());
    let mut small_producer =
        Producer::attach(Arc::clone(&small), ProcessClock::new(), tok(1)).unwrap();
    assert!(matches!(
        small_producer.try_push(&frame),
        Err(IpcError::Oversized { .. })
    ));
    assert_eq!(small_producer.position(), 0);

    // And one byte more than the message limit never gets as far as the ring: the frame layer refuses it.
    let too_big = IpcMessage::TokenChunk {
        request_id: 1,
        seq: 0,
        is_final: false,
        utf8_bytes: vec![b'x'; MAX_MESSAGE_BYTES],
    };
    assert!(matches!(
        encode_ipc(&too_big),
        Err(WireError::TooLarge { .. })
    ));
}

#[test]
fn garbage_in_a_slot_is_caught_by_the_frame_check_and_the_ring_carries_on() {
    let plan = ChannelPlan::named("tokens").unwrap();
    let region = region_for(plan);
    let mut producer = Producer::attach(Arc::clone(&region), ProcessClock::new(), tok(1)).unwrap();
    let mut consumer = Consumer::attach(Arc::clone(&region), ProcessClock::new(), tok(2)).unwrap();
    // A peer that sends bytes that are not an archive (a bug, or a hostile process): the ring has no opinion on content.
    // (Not all zeros: 40 zero bytes are a valid `Ping { seq: 0, timestamp_ns: 0 }`; see the next test.)
    for garbage in [
        vec![0xffu8; 64],
        vec![0xc8u8; 40],
        vec![0x5a; 7],
        Vec::new(),
    ] {
        producer.try_push(&garbage).unwrap();
        let verdict = consumer
            .try_pop_with(|bytes| validate_archived_ipc(bytes).map(|_| ()))
            .unwrap();
        assert!(
            verdict.is_err(),
            "{garbage:?} must not validate as a message"
        );
    }
    // The ring is fine, and a real message right after comes through.
    let message = &samples()[0];
    producer.try_push(&encode_ipc(message).unwrap()).unwrap();
    assert_eq!(
        &consumer.try_pop_with(decode_ipc).unwrap().unwrap(),
        message
    );
    assert_eq!(
        consumer.corrupt_count(),
        0,
        "bad content is not a corrupt slot"
    );
}

#[test]
fn the_frame_check_is_structure_not_authenticity() {
    // Bytes that happen to be shaped like a message are a message: 40 zero bytes are a `Ping` with both fields zero. Neither
    // the frame check nor the ring says who wrote a slot, so what keeps a stranger out of a section is the section's access
    // control (the Windows adapter's job, not built), not anything in this crate.
    let decoded = sul_wire::decode_ipc_copy(&[0u8; 40]).unwrap();
    assert_eq!(
        decoded,
        IpcMessage::Ping {
            seq: 0,
            timestamp_ns: 0
        }
    );
}

#[test]
fn a_producer_thread_and_a_consumer_thread_exchange_decoded_messages() {
    let plan = ChannelPlan::named("telemetry").unwrap();
    let region = region_for(plan);
    const N: u64 = 20_000;
    let producer = {
        let region = Arc::clone(&region);
        std::thread::spawn(move || {
            let mut p = Producer::attach(region, ProcessClock::new(), tok(1)).unwrap();
            for i in 0..N {
                let frame = encode_ipc(&IpcMessage::Telemetry(TelemetryMsg {
                    subsystem: format!("module-{}", i % 7),
                    metric: "tick_us".into(),
                    value_us: i,
                    timestamp_ns: i * 3,
                }))
                .unwrap();
                while p.try_push(&frame).is_err() {
                    std::thread::yield_now();
                }
            }
        })
    };
    let mut consumer = Consumer::attach(Arc::clone(&region), ProcessClock::new(), tok(2)).unwrap();
    let mut next = 0u64;
    while next < N {
        match consumer.try_pop_with(decode_ipc) {
            Ok(decoded) => {
                let IpcMessage::Telemetry(t) = decoded.unwrap() else {
                    panic!("wrong kind")
                };
                assert_eq!((t.value_us, t.timestamp_ns), (next, next * 3));
                assert_eq!(t.subsystem, format!("module-{}", next % 7));
                next += 1;
            }
            Err(IpcError::Empty) => std::thread::yield_now(),
            Err(other) => panic!("{other}"),
        }
    }
    producer.join().unwrap();
}

#[test]
fn the_telemetry_plan_drops_and_counts_when_full_and_the_control_plan_never_drops() {
    // Telemetry: the plan says drop and count.
    let telemetry = ChannelPlan::named("telemetry").unwrap();
    assert_eq!(telemetry.on_full, OnFull::DropAndCount);
    let region = region_for(telemetry);
    let clock = Arc::new(ManualClock::new(1));
    let mut producer = Producer::attach(Arc::clone(&region), Arc::clone(&clock), tok(1)).unwrap();
    let _consumer = Consumer::attach(Arc::clone(&region), Arc::clone(&clock), tok(2)).unwrap();
    let capacity = telemetry.capacity as u64;
    for _ in 0..capacity {
        assert_eq!(producer.push_or_drop(b"t", 2, || {}), Ok(Pushed::Sent));
    }
    for _ in 0..10 {
        assert_eq!(producer.push_or_drop(b"t", 2, || {}), Ok(Pushed::Dropped));
    }
    assert_eq!(producer.dropped_count(), 10);
    assert_eq!(producer.position(), capacity, "ten dropped, none queued");

    // Control: the plan says report, and replay the last message after a re-creation.
    let control = ChannelPlan::named("control.to_ai").unwrap();
    assert_eq!(control.on_full, OnFull::ReportWouldBlock);
    assert!(control.replay_last);
    assert_eq!(control.stream, StreamName::Control);
    let region = region_for(control);
    let mut producer = Producer::attach(Arc::clone(&region), Arc::clone(&clock), tok(1)).unwrap();
    let _consumer = Consumer::attach(Arc::clone(&region), Arc::clone(&clock), tok(2)).unwrap();
    for _ in 0..control.capacity {
        producer.try_push(b"c").unwrap();
    }
    assert_eq!(producer.try_push(b"c"), Err(IpcError::WouldBlock));
    assert_eq!(producer.dropped_count(), 0);
}
