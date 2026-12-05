//! The memory a ring lives in, as a trait: the one place the operating system comes in.
//!
//! The ring protocol ([`crate::ring`]) never touches memory directly. It asks a [`Region`] to load or store a number at an
//! offset (with a memory ordering) and to move bytes in or out. On Windows the adapter (`sul-ipc-win`, not built) maps a
//! section with `CreateFileMappingW` / `MapViewOfFile` and implements these with real atomics on the mapped view and one
//! small `unsafe` block each; everything above it, the whole protocol, is safe Rust (D-141, D-147). [`HeapRegion`] is the
//! same thing in plain heap memory, with no `unsafe` at all, so the protocol runs here under real threads and real atomics.
//!
//! The contract an implementation promises:
//!
//! * `len()` bytes, the first at an address that is a multiple of `alignment()`, and `alignment()` is at least
//!   [`BLOCK`](crate::layout::BLOCK) (128); a view from the mapping API is page-aligned, so this costs nothing.
//! * Each `load_*` / `store_*` / `compare_exchange_u64` is one atomic operation of that width at that offset, with the
//!   ordering given. Offsets are naturally aligned (1, 4, 8 bytes). Stores use `Relaxed`, `Release` or `SeqCst`; loads
//!   `Relaxed`, `Acquire` or `SeqCst`.
//! * `copy_in` and `copy_out` move bytes with no ordering of their own (the protocol orders them with the atomics around
//!   them) and are never called on bytes the other side may be writing, except by the non-consuming reader, which checks
//!   what it read afterwards ([`crate::ring::peek`]).
//! * `with_bytes` hands the closure the bytes **where they are** when the memory is shared (no copy: that is what makes a
//!   read zero-copy), starting at an address congruent to `offset` modulo 128. A heap implementation that cannot do that
//!   safely copies, and keeps the same alignment promise.
//! * Out-of-range offsets are a bug in the caller, not an input: the ring computes every offset from a size it checked
//!   against `len()` when it attached, and an implementation may panic on one.

use crate::layout::BLOCK;
use core::sync::atomic::{AtomicU64, Ordering};

pub trait Region: Send + Sync {
    /// Bytes in the region.
    fn len(&self) -> usize;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The alignment of offset 0 in memory (a power of two). A ring needs at least [`BLOCK`].
    fn alignment(&self) -> usize;

    fn load_u8(&self, offset: usize, order: Ordering) -> u8;
    fn store_u8(&self, offset: usize, value: u8, order: Ordering);
    fn load_u32(&self, offset: usize, order: Ordering) -> u32;
    fn store_u32(&self, offset: usize, value: u32, order: Ordering);
    fn load_u64(&self, offset: usize, order: Ordering) -> u64;
    fn store_u64(&self, offset: usize, value: u64, order: Ordering);

    /// Sets the word to `new` if it holds `current` (acquire and release both). `Ok(previous)` on success.
    fn compare_exchange_u64(&self, offset: usize, current: u64, new: u64) -> Result<u64, u64>;

    /// Writes `data` at `offset`.
    fn copy_in(&self, offset: usize, data: &[u8]);

    /// Fills `out` from `offset`.
    fn copy_out(&self, offset: usize, out: &mut [u8]);

    /// Runs `view` on the `len` bytes at `offset`, in place if the memory allows.
    fn with_bytes<R>(&self, offset: usize, len: usize, view: impl FnOnce(&[u8]) -> R) -> R;
}

/// One cache-line pair of storage. Its alignment is what makes a [`HeapRegion`] 128-byte aligned without `unsafe`.
#[repr(C, align(128))]
struct Line([AtomicU64; BLOCK / 8]);

impl Line {
    fn zeroed() -> Self {
        Self(core::array::from_fn(|_| AtomicU64::new(0)))
    }
}

/// A region in heap memory, zeroed, made of atomic words: the protocol's reference implementation and the region for rings
/// used inside one process. Entirely safe code. Its byte stores are compare-and-swap loops on the containing word (a store
/// of one byte never disturbs its neighbours), and `with_bytes` copies the bytes into an aligned buffer, so it is not the
/// fastest region and is not meant to be: the mapped-section adapter is.
pub struct HeapRegion {
    lines: Box<[Line]>,
    len: usize,
}

impl HeapRegion {
    /// A zeroed region of at least `len` bytes (rounded up to 128).
    pub fn new(len: usize) -> Self {
        let lines: Box<[Line]> = (0..len.div_ceil(BLOCK)).map(|_| Line::zeroed()).collect();
        let len = lines.len() * BLOCK;
        Self { lines, len }
    }

    #[inline]
    fn word(&self, offset: usize) -> &AtomicU64 {
        &self.lines[offset / BLOCK].0[(offset % BLOCK) / 8]
    }

    /// Replaces `bytes` of the word at `offset` starting `skip` bytes in, atomically with respect to other stores.
    fn merge(&self, offset: usize, skip: usize, bytes: &[u8], order: Ordering) {
        let shift = skip * 8;
        let mut value = 0u64;
        for (i, byte) in bytes.iter().enumerate() {
            value |= u64::from(*byte) << (i * 8);
        }
        let mask = if bytes.len() == 8 {
            u64::MAX
        } else {
            ((1u64 << (bytes.len() * 8)) - 1) << shift
        };
        let value = if bytes.len() == 8 {
            value
        } else {
            value << shift
        };
        // A compare-exchange loop, not `fetch_update`: newer toolchains deprecate that name (for `try_update`, which is
        // newer than this workspace's minimum Rust version), and the loop is the same operation on every version. The
        // failure ordering of a read-modify-write may not be stronger than its success ordering, and may not be `Release`:
        // `Relaxed` is right for it here.
        let word = self.word(offset);
        let mut old = word.load(Ordering::Relaxed);
        loop {
            let new = (old & !mask) | value;
            match word.compare_exchange_weak(old, new, order, Ordering::Relaxed) {
                Ok(_) => break,
                Err(seen) => old = seen,
            }
        }
    }
}

impl core::fmt::Debug for HeapRegion {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("HeapRegion")
            .field("len", &self.len)
            .finish()
    }
}

impl Region for HeapRegion {
    fn len(&self) -> usize {
        self.len
    }

    fn alignment(&self) -> usize {
        BLOCK
    }

    #[inline]
    fn load_u8(&self, offset: usize, order: Ordering) -> u8 {
        (self.word(offset).load(order) >> ((offset % 8) * 8)) as u8
    }

    #[inline]
    fn store_u8(&self, offset: usize, value: u8, order: Ordering) {
        self.merge(offset, offset % 8, &[value], order);
    }

    #[inline]
    fn load_u32(&self, offset: usize, order: Ordering) -> u32 {
        (self.word(offset).load(order) >> ((offset % 8) * 8)) as u32
    }

    #[inline]
    fn store_u32(&self, offset: usize, value: u32, order: Ordering) {
        self.merge(offset, offset % 8, &value.to_le_bytes(), order);
    }

    #[inline]
    fn load_u64(&self, offset: usize, order: Ordering) -> u64 {
        self.word(offset).load(order)
    }

    #[inline]
    fn store_u64(&self, offset: usize, value: u64, order: Ordering) {
        self.word(offset).store(value, order);
    }

    #[inline]
    fn compare_exchange_u64(&self, offset: usize, current: u64, new: u64) -> Result<u64, u64> {
        self.word(offset)
            .compare_exchange(current, new, Ordering::AcqRel, Ordering::Acquire)
    }

    fn copy_in(&self, offset: usize, data: &[u8]) {
        let mut position = offset;
        let mut rest = data;
        while !rest.is_empty() {
            let skip = position % 8;
            let take = (8 - skip).min(rest.len());
            let (now, later) = rest.split_at(take);
            if take == 8 {
                let mut word = [0u8; 8];
                word.copy_from_slice(now);
                self.word(position)
                    .store(u64::from_le_bytes(word), Ordering::Relaxed);
            } else {
                self.merge(position, skip, now, Ordering::Relaxed);
            }
            position += take;
            rest = later;
        }
    }

    fn copy_out(&self, offset: usize, out: &mut [u8]) {
        let mut position = offset;
        let mut rest = &mut *out;
        while !rest.is_empty() {
            let skip = position % 8;
            let take = (8 - skip).min(rest.len());
            let word = self.word(position).load(Ordering::Relaxed).to_le_bytes();
            let (now, later) = core::mem::take(&mut rest).split_at_mut(take);
            now.copy_from_slice(&word[skip..skip + take]);
            position += take;
            rest = later;
        }
    }

    fn with_bytes<R>(&self, offset: usize, len: usize, view: impl FnOnce(&[u8]) -> R) -> R {
        // Over-allocate and start the copy where the address is congruent to `offset` modulo 128, so the closure sees the
        // alignment the real, in-place view has.
        let mut buffer = vec![0u8; len + 2 * BLOCK];
        let base = (BLOCK - buffer.as_ptr() as usize % BLOCK) % BLOCK;
        let start = base + offset % BLOCK;
        self.copy_out(offset, &mut buffer[start..start + len]);
        view(&buffer[start..start + len])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_new_region_is_zero_and_rounds_up() {
        let region = HeapRegion::new(1);
        assert_eq!(region.len(), 128);
        assert_eq!(region.alignment(), 128);
        let region = HeapRegion::new(385);
        assert_eq!(region.len(), 512);
        for offset in (0..512).step_by(8) {
            assert_eq!(region.load_u64(offset, Ordering::Relaxed), 0);
        }
        assert!(HeapRegion::new(0).is_empty());
    }

    #[test]
    fn the_storage_is_128_byte_aligned() {
        let region = HeapRegion::new(1024);
        assert_eq!(region.lines.as_ptr() as usize % 128, 0);
    }

    #[test]
    fn narrow_stores_do_not_disturb_their_neighbours() {
        let region = HeapRegion::new(128);
        region.store_u64(0, 0x0807_0605_0403_0201, Ordering::Relaxed);
        region.store_u8(3, 0xaa, Ordering::Release);
        assert_eq!(region.load_u64(0, Ordering::Acquire), 0x0807_0605_aa03_0201);
        region.store_u32(4, 0xdead_beef, Ordering::Release);
        assert_eq!(region.load_u64(0, Ordering::Acquire), 0xdead_beef_aa03_0201);
        assert_eq!(region.load_u32(0, Ordering::Relaxed), 0xaa03_0201);
        assert_eq!(region.load_u32(4, Ordering::Relaxed), 0xdead_beef);
        for (offset, expected) in [
            (0, 0x01),
            (1, 0x02),
            (2, 0x03),
            (3, 0xaa),
            (4, 0xef),
            (7, 0xde),
        ] {
            assert_eq!(
                region.load_u8(offset, Ordering::Relaxed),
                expected,
                "{offset}"
            );
        }
        region.store_u32(0, 0, Ordering::Relaxed);
        assert_eq!(region.load_u64(0, Ordering::Relaxed), 0xdead_beef_0000_0000);
    }

    #[test]
    fn compare_exchange_succeeds_once() {
        let region = HeapRegion::new(128);
        assert_eq!(region.compare_exchange_u64(8, 0, 7), Ok(0));
        assert_eq!(region.compare_exchange_u64(8, 0, 9), Err(7));
        assert_eq!(region.load_u64(8, Ordering::Relaxed), 7);
    }

    #[test]
    fn bytes_round_trip_at_every_offset_and_length() {
        let region = HeapRegion::new(512);
        let pattern: Vec<u8> = (0..200).map(|i| (i * 7 + 3) as u8).collect();
        for offset in 0..24 {
            for len in [0, 1, 2, 7, 8, 9, 15, 16, 17, 63, 64, 65, 200] {
                let data = &pattern[..len];
                // Surround with a marker so a write past either end shows.
                region.copy_in(0, &[0x5a; 300]);
                region.copy_in(offset, data);
                let mut out = vec![0u8; len];
                region.copy_out(offset, &mut out);
                assert_eq!(out, data, "offset {offset} len {len}");
                let mut before = vec![0u8; offset];
                region.copy_out(0, &mut before);
                assert!(before.iter().all(|b| *b == 0x5a), "bytes before {offset}");
                let mut after = vec![0u8; 300 - offset - len];
                region.copy_out(offset + len, &mut after);
                assert!(
                    after.iter().all(|b| *b == 0x5a),
                    "bytes after {offset}+{len}"
                );
            }
        }
    }

    #[test]
    fn with_bytes_sees_the_bytes_at_the_alignment_of_their_offset() {
        let region = HeapRegion::new(1024);
        for offset in [0usize, 64, 128, 384, 448, 512 + 64] {
            let data: Vec<u8> = (0..100u8).collect();
            region.copy_in(offset, &data);
            region.with_bytes(offset, 100, |bytes| {
                assert_eq!(bytes, data.as_slice());
                assert_eq!(
                    bytes.as_ptr() as usize % 128,
                    offset % 128,
                    "offset {offset}"
                );
            });
        }
        assert_eq!(region.with_bytes(0, 0, |bytes| bytes.len()), 0);
    }

    #[test]
    fn byte_stores_from_two_threads_never_clobber_each_other() {
        let region = Arc::new(HeapRegion::new(128));
        let writers: Vec<_> = (0..4usize)
            .map(|lane| {
                let region = Arc::clone(&region);
                std::thread::spawn(move || {
                    for value in 0..=255u8 {
                        region.store_u8(lane, value, Ordering::Release);
                    }
                })
            })
            .collect();
        for writer in writers {
            writer.join().unwrap();
        }
        for lane in 0..4 {
            assert_eq!(region.load_u8(lane, Ordering::Acquire), 255, "lane {lane}");
        }
        assert_eq!(region.load_u32(4, Ordering::Relaxed), 0);
    }

    /// Four threads each own one byte of the same 8-byte word and count in it, reading it back before each step. A byte
    /// store that is not one atomic read-modify-write (load the word, change a byte, store the word) writes a neighbour's
    /// old value back over its newer one, and the owner then reads a count it did not write. The threads start together on
    /// a barrier so they really do contend (the test above is short enough that its threads may never overlap).
    #[test]
    fn contended_byte_stores_never_write_a_neighbour_s_old_value_back() {
        const STEPS: u32 = 200_000;
        let region = Arc::new(HeapRegion::new(128));
        let start = Arc::new(std::sync::Barrier::new(4));
        let owners: Vec<_> = (0..4usize)
            .map(|lane| {
                let region = Arc::clone(&region);
                let start = Arc::clone(&start);
                std::thread::spawn(move || {
                    start.wait();
                    let mut count = 0u8;
                    for step in 0..STEPS {
                        assert_eq!(
                            region.load_u8(lane, Ordering::Acquire),
                            count,
                            "lane {lane}, step {step}: a neighbour's store put an old value back"
                        );
                        count = count.wrapping_add(1);
                        region.store_u8(lane, count, Ordering::Release);
                    }
                })
            })
            .collect();
        for owner in owners {
            owner.join().unwrap();
        }
    }
}
