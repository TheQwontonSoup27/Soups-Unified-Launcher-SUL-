//! The standard rings: which streams exist, how big each ring is, and what its producer does when it is full.
//!
//! Ch. 7 §2.3 names four streams and gives two numbers (Control: 16 K slots; the compile-time check that a message fits the
//! 64 KB limit). It gives no slot sizes for the others; the sizes below are this crate's starting values, chosen from the
//! message sizes in the golden file and the stream's job, and **have not been measured on the target** (the ledger's `[ipc]`
//! baselines are for a later benchmark gate). They are one table so that changing one is one edit and one test.
//!
//! | Ring           | Slots  | Slot bytes | Payload | Total   | Producer when full | Replays last |
//! |----------------|--------|------------|---------|---------|--------------------|--------------|
//! | `telemetry`    | 4 096  | 256        | 192     | 1 MiB   | retry, then drop and count | no  |
//! | `tokens`       | 1 024  | 512        | 448     | 512 KiB | retry, then drop and count | no  |
//! | `capture`      | 64     | 65 600     | 65 536  | ~4 MiB  | retry, then drop and count | no  |
//! | `control.to_ai`   | 16 384 | 512     | 448     | 8 MiB   | never drops: `WouldBlock` | yes |
//! | `control.from_ai` | 16 384 | 512     | 448     | 8 MiB   | never drops: `WouldBlock` | yes |
//!
//! Every slot size is a multiple of 128 (the adjacent-line prefetcher pulls cache lines in pairs, so a slot header that
//! starts on a 128-byte boundary never shares a pair with the tail of the slot before it; D-151 left this open for `sul-ipc`)
//! except `capture`, whose slot is exactly the largest a message plus its header can be ([`SLOT_MAX_BYTES`]) so a maximal
//! message fits. Control has two rings (one per direction), because a ring has one producer.
//!
//! The spec's Telemetry stream is "multi-consumer", and its producers are more than one process (module chapters add
//! telemetry variants, some sent by other processes, such as `MusicTelemetryMsg` from `sul-music.exe`): neither fits a
//! ring with one producer and one consumer. The design here is one ring per producer process, so the table has one
//! telemetry ring and the host makes more of the same size for each further producer; a consumer that needs to look
//! without taking uses [`crate::peek`]. That is a reading of the spec, flagged in decision 0019.

use crate::error::IpcError;
use crate::layout::Spec;
use sul_ipc_types::{SLOT_MAX_BYTES, StreamName};

/// What a producer does when its ring is full.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnFull {
    /// Retry a few times and then drop the message, counted in the ring ([`crate::Producer::push_or_drop`]). For a stream
    /// where the next message supersedes the last (telemetry, token deltas that the window can resync from, frames).
    DropAndCount,
    /// Never drop: [`IpcError::WouldBlock`] goes to the caller, who decides. For control messages, where a lost message is
    /// a lost command.
    ReportWouldBlock,
}

/// One ring of the standard set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelPlan {
    /// The name `sul-ipc dump --stream` takes, `control.to_ai` for the two Control directions.
    pub name: &'static str,
    pub stream: StreamName,
    pub capacity: u32,
    pub slot_bytes: u32,
    pub on_full: OnFull,
    /// The producer keeps its last message so it can send it again to a re-created ring ([`crate::Producer::retain_last`]).
    pub replay_last: bool,
}

impl ChannelPlan {
    /// The checked size of this ring.
    pub fn spec(&self) -> Result<Spec, IpcError> {
        Spec::new(self.stream, self.capacity, self.slot_bytes)
    }

    /// The plan with this name (`"telemetry"`, `"control.to_ai"`, ...).
    pub fn named(name: &str) -> Option<&'static ChannelPlan> {
        STANDARD.iter().find(|plan| plan.name == name)
    }

    /// Every plan of a stream, in table order.
    pub fn of(stream: StreamName) -> impl Iterator<Item = &'static ChannelPlan> {
        STANDARD.iter().filter(move |plan| plan.stream == stream)
    }
}

/// The standard rings, in the order the host makes them.
pub const STANDARD: [ChannelPlan; 5] = [
    ChannelPlan {
        name: "telemetry",
        stream: StreamName::Telemetry,
        capacity: 4096,
        slot_bytes: 256,
        on_full: OnFull::DropAndCount,
        replay_last: false,
    },
    ChannelPlan {
        name: "tokens",
        stream: StreamName::Tokens,
        capacity: 1024,
        slot_bytes: 512,
        on_full: OnFull::DropAndCount,
        replay_last: false,
    },
    ChannelPlan {
        name: "capture",
        stream: StreamName::Capture,
        capacity: 64,
        slot_bytes: SLOT_MAX_BYTES as u32,
        on_full: OnFull::DropAndCount,
        replay_last: false,
    },
    ChannelPlan {
        name: "control.to_ai",
        stream: StreamName::Control,
        capacity: 16_384,
        slot_bytes: 512,
        on_full: OnFull::ReportWouldBlock,
        replay_last: true,
    },
    ChannelPlan {
        name: "control.from_ai",
        stream: StreamName::Control,
        capacity: 16_384,
        slot_bytes: 512,
        on_full: OnFull::ReportWouldBlock,
        replay_last: true,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use sul_ipc_types::{MAX_MESSAGE_BYTES, SLOT_HEADER_BYTES};

    #[test]
    fn every_standard_ring_has_a_valid_size_and_unique_name() {
        let names: HashSet<&str> = STANDARD.iter().map(|p| p.name).collect();
        assert_eq!(names.len(), STANDARD.len());
        for plan in &STANDARD {
            let spec = plan.spec().unwrap_or_else(|e| panic!("{}: {e}", plan.name));
            assert_eq!(spec.stream(), plan.stream);
            assert_eq!(ChannelPlan::named(plan.name), Some(plan));
        }
        assert_eq!(ChannelPlan::named("nope"), None);
        // Whole names only: a prefix is not a name.
        for prefix in ["", "tele", "control", "control.to", "control.from_a"] {
            assert_eq!(ChannelPlan::named(prefix), None, "{prefix:?}");
        }
    }

    #[test]
    fn all_four_streams_have_a_ring_and_control_has_two() {
        for stream in StreamName::ALL {
            let count = ChannelPlan::of(stream).count();
            assert_eq!(
                count,
                if stream == StreamName::Control { 2 } else { 1 },
                "{stream:?}"
            );
        }
    }

    #[test]
    fn control_has_the_spec_s_16k_slots() {
        for plan in ChannelPlan::of(StreamName::Control) {
            assert_eq!(plan.capacity, 16 * 1024);
        }
    }

    #[test]
    fn slot_sizes_are_multiples_of_128_except_the_largest_message_slot() {
        for plan in &STANDARD {
            if plan.slot_bytes as usize == SLOT_MAX_BYTES {
                assert_eq!(plan.stream, StreamName::Capture);
                assert_eq!(
                    plan.slot_bytes as usize,
                    MAX_MESSAGE_BYTES + SLOT_HEADER_BYTES
                );
            } else {
                assert_eq!(plan.slot_bytes % 128, 0, "{}", plan.name);
            }
        }
    }

    /// The golden file's samples are 40 to 64 bytes; the small rings must hold them with room, and the capture ring must hold a
    /// message of the largest size.
    #[test]
    fn the_rings_hold_the_messages_their_streams_carry() {
        for plan in &STANDARD {
            let spec = plan.spec().unwrap();
            match plan.stream {
                StreamName::Capture => assert!(spec.holds_largest_message()),
                _ => assert!(spec.payload_capacity() >= 192, "{}", plan.name),
            }
        }
    }

    #[test]
    fn only_control_never_drops_and_only_control_replays() {
        for plan in &STANDARD {
            let control = plan.stream == StreamName::Control;
            assert_eq!(
                plan.on_full == OnFull::ReportWouldBlock,
                control,
                "{}",
                plan.name
            );
            assert_eq!(plan.replay_last, control, "{}", plan.name);
        }
    }

    /// The whole set stays small enough to be mapped without notice (the ledger has no memory baseline for the rings yet:
    /// this is the number to look at when one is written).
    #[test]
    fn the_standard_set_is_under_32_mib() {
        let total: usize = STANDARD
            .iter()
            .map(|p| p.spec().unwrap().section_bytes())
            .sum();
        assert!(total < 32 * 1024 * 1024, "{total}");
    }
}
