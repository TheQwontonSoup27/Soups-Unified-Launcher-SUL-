//! The bytes of a ring section: where each field is, and the checked size ([`Spec`]).
//!
//! ```text
//! offset  0   block 0: written when the ring is made or re-made, read by everyone
//!             0 magic u32 "SULW"   4 version u16   6 stream u8   7 reserved (0)   8 capacity u32   12 slot_bytes u32
//!             16 generation u64    24 state u32 (0 = not live, 1 = live)
//! offset 128  block 1: written only by the producer
//!             128 head u64 (the next position to publish)   136 producer claim u64   144 producer heartbeat u64 (ns)
//!             152 would-block count u64   160 dropped count u64
//! offset 256  block 2: written only by the consumer
//!             256 tail u64 (the next position to read)      264 consumer claim u64   272 consumer heartbeat u64 (ns)
//!             280 corrupt-slot count u64
//! offset 384  slot 0, slot 1, ... slot (capacity - 1), each `slot_bytes` long
//!             slot: 0 state u8   8 seq u64   16 timestamp u64   24 len u32   64 payload (the slot header is `sul-ipc-types`')
//! ```
//!
//! Blocks 1 and 2 are 128 bytes apart, one per side, so the producer's stores never share a cache line (or the adjacent line
//! the hardware prefetcher pairs it with) with the consumer's. Block 1 and block 2 sit where `WireRingHeader` puts `head`
//! and `tail` on x86-64 (a test checks), so the two headers agree on the part the hot path touches. The first block is read
//! by both sides and written only when the ring is made, so reading it costs nothing.
//!
//! **Zero is not live.** A region that was never set up reads as all zeros: magic 0, state 0. Both fail closed.
//!
//! Integers are little-endian: the section is shared by processes on one machine, and every target is little-endian
//! (checked at compile time).

use crate::error::IpcError;
use sul_ipc_types::{
    MAX_MESSAGE_BYTES, SLOT_HEADER_BYTES, SLOT_LEN_OFFSET, SLOT_SEQ_OFFSET, SLOT_STATE_OFFSET,
    SLOT_TIMESTAMP_OFFSET, StreamName, WireRingHeader,
};
use sul_ring::RingGeometry;

const _: () = assert!(cfg!(target_endian = "little"));

/// Bytes between the blocks, and the alignment every region must give the section.
pub const BLOCK: usize = 128;
/// The header: three blocks. Slots start right after it, so slot 0 is 128-byte aligned.
pub const HEADER_BYTES: usize = 3 * BLOCK;

pub const MAGIC: u32 = WireRingHeader::MAGIC;
pub const VERSION: u16 = WireRingHeader::VERSION;

// Block 0: written at creation.
pub const OFF_MAGIC: usize = 0;
/// Holds `version` (low 16 bits), `stream` (bits 16 to 23) and a reserved byte (bits 24 to 31, zero).
pub const OFF_VERSION_STREAM: usize = 4;
pub const OFF_CAPACITY: usize = 8;
pub const OFF_SLOT_BYTES: usize = 12;
pub const OFF_GENERATION: usize = 16;
pub const OFF_STATE: usize = 24;

// Block 1: the producer's.
pub const OFF_HEAD: usize = BLOCK;
pub const OFF_PRODUCER_CLAIM: usize = BLOCK + 8;
pub const OFF_PRODUCER_BEAT: usize = BLOCK + 16;
pub const OFF_WOULD_BLOCK: usize = BLOCK + 24;
pub const OFF_DROPPED: usize = BLOCK + 32;

// Block 2: the consumer's.
pub const OFF_TAIL: usize = 2 * BLOCK;
pub const OFF_CONSUMER_CLAIM: usize = 2 * BLOCK + 8;
pub const OFF_CONSUMER_BEAT: usize = 2 * BLOCK + 16;
pub const OFF_CORRUPT: usize = 2 * BLOCK + 24;

/// `state` word of block 0.
pub const RING_NOT_LIVE: u32 = 0;
pub const RING_LIVE: u32 = 1;

/// The checked size of one ring: its stream and its geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spec {
    stream: StreamName,
    geometry: RingGeometry,
}

impl Spec {
    /// Checks a size. `capacity` is a power of two; `slot_bytes` a multiple of 64 that holds a slot header and at least one
    /// aligned block, within the largest message plus header, and the whole section must stay within the ring limit.
    pub fn new(stream: StreamName, capacity: u32, slot_bytes: u32) -> Result<Self, IpcError> {
        // `RingGeometry` also keeps the slots within `RING_MAX_BYTES`, so the section is that plus a header of 384 bytes.
        let geometry = RingGeometry::new(capacity, slot_bytes)?;
        Ok(Self { stream, geometry })
    }

    pub fn stream(&self) -> StreamName {
        self.stream
    }

    pub fn capacity(&self) -> u32 {
        self.geometry.capacity()
    }

    pub fn slot_bytes(&self) -> u32 {
        self.geometry.slot_bytes()
    }

    /// Largest payload one slot holds.
    pub fn payload_capacity(&self) -> usize {
        self.geometry.payload_capacity()
    }

    /// Whether a message of the largest allowed size fits one slot.
    pub fn holds_largest_message(&self) -> bool {
        self.payload_capacity() >= MAX_MESSAGE_BYTES
    }

    /// Bytes of the whole section: the header and every slot.
    pub fn section_bytes(&self) -> usize {
        HEADER_BYTES + self.geometry.total_bytes()
    }

    /// `position & mask` is the slot index.
    #[inline]
    pub(crate) fn mask(&self) -> u64 {
        u64::from(self.geometry.capacity()) - 1
    }

    /// Byte offset of the slot a position maps to.
    #[inline]
    pub(crate) fn slot_offset(&self, position: u64) -> usize {
        // `index < capacity <= 1 << 20` and `slot_bytes <= 65600`, so this stays inside the section (checked at creation).
        HEADER_BYTES + (position & self.mask()) as usize * self.geometry.slot_bytes() as usize
    }
}

// The slot header's fields, relative to the slot's first byte.
pub(crate) const SLOT_STATE: usize = SLOT_STATE_OFFSET;
pub(crate) const SLOT_SEQ: usize = SLOT_SEQ_OFFSET;
pub(crate) const SLOT_TIMESTAMP: usize = SLOT_TIMESTAMP_OFFSET;
pub(crate) const SLOT_LEN: usize = SLOT_LEN_OFFSET;
pub(crate) const SLOT_PAYLOAD: usize = SLOT_HEADER_BYTES;

/// The header's word 1: `version | stream << 16`.
pub(crate) fn version_stream_word(stream: StreamName) -> u32 {
    u32::from(VERSION) | (u32::from(stream as u8) << 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_do_not_overlap_and_the_fields_fit_their_block() {
        const {
            assert!(OFF_SLOT_BYTES + 4 <= OFF_GENERATION);
            assert!(OFF_GENERATION + 8 <= OFF_STATE);
            assert!(OFF_STATE + 4 <= BLOCK);
            assert!(OFF_DROPPED + 8 <= OFF_TAIL);
            assert!(OFF_CORRUPT + 8 <= HEADER_BYTES);
            assert!(OFF_HEAD >= BLOCK && OFF_TAIL >= 2 * BLOCK);
        }
        // Every 8-byte field is 8-aligned and every 4-byte field is 4-aligned: the region's atomics need that.
        for offset in [
            OFF_GENERATION,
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
            assert_eq!(offset % 8, 0, "{offset}");
        }
        for offset in [
            OFF_MAGIC,
            OFF_VERSION_STREAM,
            OFF_CAPACITY,
            OFF_SLOT_BYTES,
            OFF_STATE,
        ] {
            assert_eq!(offset % 4, 0, "{offset}");
        }
        assert_eq!(HEADER_BYTES % BLOCK, 0);
    }

    /// The three blocks have three owners: what both read and the creator writes, what only the producer writes, what only
    /// the consumer writes. A field in the wrong block shares a cache-line pair with the other side's hot field.
    #[test]
    fn every_field_lives_in_its_owner_s_block() {
        for offset in [
            OFF_MAGIC,
            OFF_VERSION_STREAM,
            OFF_CAPACITY,
            OFF_SLOT_BYTES,
            OFF_GENERATION,
            OFF_STATE,
        ] {
            assert_eq!(offset / BLOCK, 0, "header field at {offset}");
        }
        for offset in [
            OFF_HEAD,
            OFF_PRODUCER_CLAIM,
            OFF_PRODUCER_BEAT,
            OFF_WOULD_BLOCK,
            OFF_DROPPED,
        ] {
            assert_eq!(offset / BLOCK, 1, "producer field at {offset}");
        }
        for offset in [OFF_TAIL, OFF_CONSUMER_CLAIM, OFF_CONSUMER_BEAT, OFF_CORRUPT] {
            assert_eq!(offset / BLOCK, 2, "consumer field at {offset}");
        }
    }

    /// The section's `head` and `tail` sit where the frozen `WireRingHeader` puts them (x86-64, where `CachePadded` is 128
    /// bytes), and its first fields too.
    #[test]
    #[cfg(target_arch = "x86_64")]
    fn the_hot_fields_sit_where_wire_ring_header_puts_them() {
        use core::mem::{offset_of, size_of};
        assert_eq!(offset_of!(WireRingHeader, magic), OFF_MAGIC);
        assert_eq!(offset_of!(WireRingHeader, version), OFF_VERSION_STREAM);
        assert_eq!(offset_of!(WireRingHeader, capacity_pow2), OFF_CAPACITY);
        assert_eq!(offset_of!(WireRingHeader, slot_bytes), OFF_SLOT_BYTES);
        assert_eq!(offset_of!(WireRingHeader, head), OFF_HEAD);
        assert_eq!(offset_of!(WireRingHeader, tail), OFF_TAIL);
        assert_eq!(size_of::<WireRingHeader>(), HEADER_BYTES);
    }

    #[test]
    fn a_spec_gets_the_same_checks_as_the_in_process_ring() {
        assert!(Spec::new(StreamName::Telemetry, 4096, 256).is_ok());
        for (capacity, slot) in [
            (0, 256),
            (3, 256),
            (4096, 100),
            (4096, 64),
            (4096, 65664),
            (1 << 21, 128),
        ] {
            assert!(
                matches!(
                    Spec::new(StreamName::Telemetry, capacity, slot),
                    Err(IpcError::BadSection(_))
                ),
                "{capacity} x {slot}"
            );
        }
        // Capacity and slot size each fine, the product above the limit.
        assert!(matches!(
            Spec::new(StreamName::Capture, 1 << 20, 65600),
            Err(IpcError::BadSection(_))
        ));
    }

    #[test]
    fn offsets_stay_inside_the_section_for_every_position() {
        let spec = Spec::new(StreamName::Control, 16, 512).unwrap();
        assert_eq!(spec.section_bytes(), HEADER_BYTES + 16 * 512);
        for position in (0..64).chain([u64::MAX, u64::MAX - 1, 1 << 40]) {
            let offset = spec.slot_offset(position);
            assert!(offset >= HEADER_BYTES);
            assert!(offset + spec.slot_bytes() as usize <= spec.section_bytes());
            assert_eq!((offset - HEADER_BYTES) % spec.slot_bytes() as usize, 0);
        }
        assert_eq!(
            spec.slot_offset(0),
            spec.slot_offset(16),
            "the position wraps"
        );
        assert_ne!(spec.slot_offset(0), spec.slot_offset(1));
    }

    #[test]
    fn the_largest_slot_holds_the_largest_message() {
        let big = Spec::new(
            StreamName::Capture,
            64,
            sul_ipc_types::SLOT_MAX_BYTES as u32,
        )
        .unwrap();
        assert!(big.holds_largest_message());
        let small = Spec::new(StreamName::Telemetry, 4096, 256).unwrap();
        assert!(!small.holds_largest_message());
        assert_eq!(small.payload_capacity(), 256 - SLOT_HEADER_BYTES);
    }

    #[test]
    fn the_version_word_carries_the_stream() {
        for stream in StreamName::ALL {
            let word = version_stream_word(stream);
            assert_eq!(word & 0xffff, u32::from(VERSION));
            assert_eq!((word >> 16) & 0xff, u32::from(stream as u8));
            assert_eq!(word >> 24, 0);
        }
    }
}
