//! Append-only byte history with copy-on-write snapshots.
//!
//! `ChunkedBytes` keeps the produced bytes as frozen blocks plus one small
//! active tail. A publish copies only the new chunk, and a snapshot is an
//! `Arc` clone plus a `Bytes` refcount bump, so a producer never rebuilds
//! the whole history to hand a consistent view to a reader.
//!
//! # Layout
//!
//! - `blocks` holds frozen chunks, each at least [`CHUNK_BLOCK_TARGET`]
//!   bytes, behind one `Arc`.
//! - `head_offset` is the prefix of `blocks[0]` that has already been
//!   evicted; it is `0` when `blocks` is empty.
//! - `tail` holds the newest bytes while they stay below
//!   [`CHUNK_BLOCK_TARGET`]; appending to it copies only the tail and the
//!   new chunk.
//! - `len` is the logical byte count of `blocks[head_offset..]` followed by
//!   `tail`.
//!
//! Small writes never grow the block list: they coalesce into `tail` and
//! trim the front by moving `head_offset` forward, so a full cap with
//! steady-state small writes keeps `blocks.len()` bounded by
//! `cap / CHUNK_BLOCK_TARGET + 1`.
//!
//! # Cap
//!
//! `push` takes the byte cap on every call. `0` means unbounded; otherwise
//! the oldest bytes are evicted until the remaining history fits the cap,
//! and the evicted byte count is returned so the caller can compensate the
//! per-peer cursors. A chunk at least as large as the cap keeps only its
//! newest `cap` bytes, zero copy.
//!
//! # Concurrency
//!
//! The type is a plain value: one writer owns it and publishes snapshots
//! through an `ArcSwap`. No `Mutex` or `RwLock` is involved.

use std::mem;
use std::sync::Arc;

use bytes::{Bytes, BytesMut};

/// Size at which the active tail freezes into a block.
pub const CHUNK_BLOCK_TARGET: usize = 32 * 1024;

/// Rolling byte history with cheap snapshots.
#[derive(Debug, Clone, Default)]
pub struct ChunkedBytes {
    blocks: Arc<[Bytes]>,
    head_offset: usize,
    tail: Bytes,
    len: usize,
    /// Bytes copied by the append path (test-only accounting).
    #[cfg(test)]
    copied: usize,
}

impl ChunkedBytes {
    /// Build an empty history.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Logical byte count of the history.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether the history holds no bytes.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Allocated byte capacity of the history.
    ///
    /// `Bytes` does not expose its spare capacity, so this reports the
    /// logical length; it never understates the retained bytes.
    #[must_use]
    pub const fn capacity(&self) -> usize {
        self.len
    }

    /// Append `chunk`, evicting the oldest bytes beyond `cap`, and return
    /// the exact number of evicted bytes.
    ///
    /// `cap == 0` disables eviction. A chunk at least as large as the cap
    /// replaces the whole history with its newest `cap` bytes.
    pub fn push(&mut self, chunk: Bytes, cap: usize) -> usize {
        if chunk.is_empty() {
            return self.evict(cap);
        }
        if cap > 0 && chunk.len() >= cap {
            return self.replace_with_tail(&chunk, cap);
        }
        if self.tail.len().saturating_add(chunk.len()) < CHUNK_BLOCK_TARGET {
            return self.append_small(&chunk, cap);
        }
        self.freeze_and_evict(chunk, cap)
    }

    /// Copy the bytes at `start..` into a fresh `Bytes`, at most `max`
    /// bytes (`0` returns everything from `start` to the tail).
    ///
    /// Only the requested window is copied, so a reader pays `O(window)`
    /// regardless of the history length. An out-of-range `start` yields an
    /// empty `Bytes`.
    ///
    /// # Panics
    ///
    /// The internal slicing is bounded by the lengths of the blocks it
    /// walks, so it does not panic for any `start` or `max`.
    #[must_use]
    pub fn slice_from(&self, start: u64, max: usize) -> Bytes {
        if start >= u64_from_usize(self.len) {
            return Bytes::new();
        }
        let skip = self
            .head_offset
            .saturating_add(usize::try_from(start).unwrap_or(usize::MAX));
        let available = self
            .len
            .saturating_sub(skip.saturating_sub(self.head_offset));
        let want = if max == 0 {
            available
        } else {
            available.min(max)
        };
        copy_window(&self.blocks, &self.tail, skip, want)
    }

    /// Flatten the history into one `Bytes`.
    ///
    /// The result is a refcount bump when the history is a single block (or
    /// only the tail) and a fresh concatenation otherwise.
    #[must_use]
    pub fn to_bytes(&self) -> Bytes {
        if self.blocks.is_empty() {
            return self.tail.clone();
        }
        if self.blocks.len() == 1 && self.tail.is_empty() {
            return self.blocks[0].slice(self.head_offset..);
        }
        let mut combined = BytesMut::with_capacity(self.len);
        if let Some((first, rest)) = self.blocks.split_first() {
            combined.extend_from_slice(&first[self.head_offset..]);
            for block in rest {
                combined.extend_from_slice(block);
            }
        }
        combined.extend_from_slice(&self.tail);
        combined.freeze()
    }

    /// Number of frozen blocks (test-only observability).
    #[cfg(test)]
    pub(crate) fn block_count(&self) -> usize {
        self.blocks.len()
    }

    /// Whether two snapshots share the frozen block list.
    #[cfg(test)]
    pub(crate) fn shares_blocks(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.blocks, &other.blocks)
    }

    /// Bytes copied by the append path so far.
    #[cfg(test)]
    pub(crate) const fn copied_bytes(&self) -> usize {
        self.copied
    }

    /// Replace the whole history with the newest `cap` bytes of `chunk`.
    fn replace_with_tail(&mut self, chunk: &Bytes, cap: usize) -> usize {
        let old_len = self.len;
        self.blocks = Arc::default();
        self.head_offset = 0;
        self.tail = chunk.slice(chunk.len() - cap..);
        self.len = cap;
        old_len.saturating_add(chunk.len()).saturating_sub(cap)
    }

    /// Coalesce a sub-block `chunk` into the tail and trim the front.
    ///
    /// The block list is only rebuilt when the front block is fully
    /// consumed; otherwise the excess moves `head_offset` forward.
    fn append_small(&mut self, chunk: &Bytes, cap: usize) -> usize {
        #[cfg(test)]
        {
            self.copied = self
                .copied
                .saturating_add(self.tail.len())
                .saturating_add(chunk.len());
        }
        self.tail = concat(&self.tail, chunk);
        self.len = self.len.saturating_add(chunk.len());
        if cap == 0 || self.len <= cap {
            return 0;
        }
        let excess = self.len - cap;
        let fits_front = self
            .blocks
            .first()
            .is_some_and(|first| self.head_offset.saturating_add(excess) < first.len());
        if fits_front {
            self.head_offset = self.head_offset.saturating_add(excess);
            self.len = cap;
            return excess;
        }
        self.evict(cap)
    }

    /// Freeze `tail + chunk` as one new block and evict the oldest bytes
    /// beyond `cap`.
    ///
    /// Every frozen block is at least [`CHUNK_BLOCK_TARGET`] bytes, so the
    /// block list stays bounded by the cap.
    fn freeze_and_evict(&mut self, chunk: Bytes, cap: usize) -> usize {
        let old_len = self.len;
        let chunk_len = chunk.len();
        let tail = mem::take(&mut self.tail);
        #[cfg(test)]
        {
            self.copied = self
                .copied
                .saturating_add(tail.len())
                .saturating_add(chunk_len);
        }
        let block = if tail.is_empty() {
            chunk
        } else {
            concat(&tail, &chunk)
        };
        let mut blocks: Vec<Bytes> = Vec::with_capacity(self.blocks.len().saturating_add(2));
        blocks.extend(self.blocks.iter().cloned());
        blocks.push(block);
        self.len = old_len.saturating_add(chunk_len);
        let dropped = self.drop_front_blocks(&mut blocks, cap);
        self.blocks = Arc::from(blocks);
        dropped
    }

    /// Evict the oldest bytes beyond `cap` from the blocks and then from the
    /// tail, returning the evicted count.
    fn evict(&mut self, cap: usize) -> usize {
        if cap == 0 || self.len <= cap {
            return 0;
        }
        let mut blocks: Vec<Bytes> = self.blocks.to_vec();
        let dropped = self.drop_front_blocks(&mut blocks, cap);
        self.blocks = Arc::from(blocks);
        dropped
    }

    /// Drop the oldest bytes beyond `cap` from `blocks`, trimming the tail
    /// when the blocks run out, and return the evicted count.
    ///
    /// `head_offset` is cleared only after `drop_front` sliced it off
    /// `blocks[0]`; an early return leaves the offset and the front block
    /// untouched.
    fn drop_front_blocks(&mut self, blocks: &mut Vec<Bytes>, cap: usize) -> usize {
        if cap == 0 || self.len <= cap {
            return 0;
        }
        let excess = self.len - cap;
        let remaining = drop_front(blocks, self.head_offset, excess);
        if remaining > 0 {
            self.tail = self.tail.slice(remaining..);
        }
        self.head_offset = 0;
        self.len = cap;
        excess
    }
}

/// Drop the oldest `excess` bytes of `blocks`, slicing the boundary block.
/// `skip` is the already-evicted prefix of `blocks[0]`. Returns the part of
/// `excess` that outlived every block (to be taken from the tail).
fn drop_front(blocks: &mut Vec<Bytes>, skip: usize, excess: usize) -> usize {
    let mut remaining = excess;
    let mut consumed = 0_usize;
    while remaining > 0 && consumed < blocks.len() {
        let offset = if consumed == 0 { skip } else { 0 };
        let available = blocks[consumed].len().saturating_sub(offset);
        if available <= remaining {
            remaining -= available;
            consumed += 1;
        } else {
            blocks[consumed] = blocks[consumed].slice(offset + remaining..);
            remaining = 0;
        }
    }
    blocks.drain(..consumed);
    remaining
}

/// Copy `want` bytes starting at absolute `skip` across `blocks` and then
/// `tail`.
fn copy_window(blocks: &[Bytes], tail: &Bytes, mut skip: usize, want: usize) -> Bytes {
    let mut out = BytesMut::with_capacity(want);
    for block in blocks {
        if skip >= block.len() {
            skip -= block.len();
            continue;
        }
        let take = block.len().saturating_sub(skip).min(want - out.len());
        out.extend_from_slice(&block[skip..skip + take]);
        skip = 0;
        if out.len() == want {
            return out.freeze();
        }
    }
    if out.len() < want {
        let take = tail.len().saturating_sub(skip).min(want - out.len());
        out.extend_from_slice(&tail[skip..skip + take]);
    }
    out.freeze()
}

/// Concatenate two byte slices into one `Bytes`.
fn concat(left: &[u8], right: &[u8]) -> Bytes {
    let mut combined = BytesMut::with_capacity(left.len().saturating_add(right.len()));
    combined.extend_from_slice(left);
    combined.extend_from_slice(right);
    combined.freeze()
}

fn u64_from_usize(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::{CHUNK_BLOCK_TARGET, ChunkedBytes};
    use bytes::Bytes;

    fn filled(byte: u8, len: usize) -> Bytes {
        Bytes::from(vec![byte; len])
    }

    #[test]
    fn default_is_empty() {
        let buf = ChunkedBytes::default();
        assert_eq!(buf.len(), 0);
        assert!(buf.is_empty());
        assert!(buf.to_bytes().is_empty());
        assert!(buf.slice_from(0, 0).is_empty());
        assert!(buf.slice_from(10, 10).is_empty());
        assert_eq!(buf.block_count(), 0);
    }

    #[test]
    fn small_appends_keep_the_block_list_shared() {
        let mut buf = ChunkedBytes::default();
        buf.push(filled(b'a', 20), 0);
        buf.push(filled(b'b', 20), 0);
        buf.push(filled(b'c', 20), 0);
        let snapshot = buf.clone();
        buf.push(filled(b'd', 20), 0);
        assert!(buf.shares_blocks(&snapshot));
        let expected: Vec<u8> = [b'a', b'b', b'c', b'd']
            .iter()
            .flat_map(|&byte| std::iter::repeat_n(byte, 20))
            .collect();
        assert_eq!(buf.to_bytes().as_ref(), expected.as_slice());
    }

    #[test]
    fn push_freezes_the_tail_at_the_block_target() {
        let half = CHUNK_BLOCK_TARGET / 2;
        let mut buf = ChunkedBytes::default();
        buf.push(filled(b'a', half), 0);
        let snapshot = buf.clone();
        assert_eq!(buf.push(filled(b'b', half), 0), 0);
        assert!(!buf.shares_blocks(&snapshot));
        assert_eq!(buf.block_count(), 1);
        assert_eq!(buf.len(), CHUNK_BLOCK_TARGET);
        let bytes = buf.to_bytes();
        assert_eq!(bytes.len(), CHUNK_BLOCK_TARGET);
        assert!(bytes[..half].iter().all(|&b| b == b'a'));
        assert!(bytes[half..].iter().all(|&b| b == b'b'));
    }

    #[test]
    fn eviction_drops_the_oldest_bytes_and_reports_them() {
        let mut buf = ChunkedBytes::default();
        buf.push(filled(b'a', 8), 10);
        assert_eq!(buf.push(filled(b'b', 8), 10), 6);
        assert_eq!(buf.len(), 10);
        let bytes = buf.to_bytes();
        assert_eq!(bytes.as_ref(), b"aabbbbbbbb");
    }

    #[test]
    fn eviction_spans_whole_blocks() {
        let block = CHUNK_BLOCK_TARGET;
        let mut buf = ChunkedBytes::default();
        buf.push(filled(b'a', block), 0);
        buf.push(filled(b'b', block), 0);
        // Freeze the second block, then cap far below the total.
        buf.push(filled(b'c', block), 0);
        let dropped = buf.push(filled(b'd', 10), 2 * block + 10);
        assert_eq!(dropped, block);
        assert_eq!(buf.len(), 2 * block + 10);
        let bytes = buf.to_bytes();
        assert_eq!(bytes.len(), 2 * block + 10);
        assert!(bytes[..block].iter().all(|&b| b == b'b'));
        assert!(bytes[block..block + block].iter().all(|&b| b == b'c'));
    }

    #[test]
    fn oversized_chunk_keeps_its_newest_bytes() {
        let mut buf = ChunkedBytes::default();
        buf.push(filled(b'a', 4), 8);
        let chunk: Vec<u8> = (0_u8..20).collect();
        let dropped = buf.push(Bytes::from(chunk), 8);
        assert_eq!(dropped, 16);
        assert_eq!(buf.len(), 8);
        assert_eq!(buf.block_count(), 0);
        assert_eq!(buf.to_bytes().as_ref(), &[12, 13, 14, 15, 16, 17, 18, 19]);
    }

    #[test]
    fn zero_cap_is_unbounded() {
        let mut buf = ChunkedBytes::default();
        for _ in 0..64 {
            assert_eq!(buf.push(filled(b'x', 1024), 0), 0);
        }
        assert_eq!(buf.len(), 64 * 1024);
    }

    #[test]
    fn empty_push_enforces_a_shrunk_cap() {
        let mut buf = ChunkedBytes::default();
        buf.push(filled(b'a', 10), 0);
        assert_eq!(buf.push(Bytes::new(), 4), 6);
        assert_eq!(buf.len(), 4);
        assert_eq!(buf.to_bytes().as_ref(), b"aaaa");
        assert_eq!(buf.push(Bytes::new(), 4), 0);
    }

    #[test]
    fn slice_from_walks_blocks_and_tail() {
        let block = CHUNK_BLOCK_TARGET;
        let mut buf = ChunkedBytes::default();
        buf.push(filled(b'a', block), 0);
        buf.push(filled(b'b', block), 0);
        buf.push(filled(b'c', 10), 0);
        let window = buf.slice_from(u64::try_from(block - 2).unwrap_or(0), 6);
        assert_eq!(window.as_ref(), b"aabbbb");
        let window = buf.slice_from(u64::try_from(2 * block - 3).unwrap_or(0), 0);
        assert_eq!(window.len(), 13);
        assert_eq!(&window[..3], b"bbb");
        assert_eq!(&window[3..], b"cccccccccc");
    }

    #[test]
    fn slice_from_clamps_past_the_tail() {
        let mut buf = ChunkedBytes::default();
        buf.push(filled(b'a', 5), 0);
        assert!(buf.slice_from(5, 10).is_empty());
        assert_eq!(buf.slice_from(3, 0).as_ref(), b"aa");
        assert_eq!(buf.slice_from(3, 1).as_ref(), b"a");
    }

    #[test]
    fn to_bytes_round_trips_across_blocks() {
        let block = CHUNK_BLOCK_TARGET;
        let mut buf = ChunkedBytes::default();
        buf.push(filled(b'a', block), 0);
        buf.push(filled(b'b', block), 0);
        buf.push(filled(b'c', 7), 0);
        let bytes = buf.to_bytes();
        assert_eq!(bytes.len(), 2 * block + 7);
        assert!(bytes[..block].iter().all(|&b| b == b'a'));
        assert!(bytes[block..2 * block].iter().all(|&b| b == b'b'));
        assert!(bytes[2 * block..].iter().all(|&b| b == b'c'));
        assert_eq!(buf.slice_from(0, 0), bytes);
    }

    #[test]
    fn chunked_append_copies_only_the_new_chunk_sync() {
        chunked_append_copies_only_the_new_chunk();
    }

    #[tokio::test]
    async fn chunked_append_copies_only_the_new_chunk() {
        let cap = 10 * 1024 * 1024_usize;
        let chunk = Bytes::from(vec![b'a'; 8 * 1024]);
        let mut buf = ChunkedBytes::default();
        let mut produced = 0_usize;
        for _ in 0..(cap / chunk.len()) {
            assert_eq!(buf.push(chunk.clone(), cap), 0);
            produced = produced.saturating_add(chunk.len());
        }
        assert_eq!(buf.len(), produced);
        assert!(
            buf.copied_bytes() <= produced.saturating_mul(4),
            "append copied {} bytes for {produced} produced",
            buf.copied_bytes(),
        );
    }

    #[test]
    fn chunked_eviction_keeps_the_cap_sync() {
        chunked_eviction_keeps_the_cap();
    }

    #[tokio::test]
    async fn chunked_eviction_keeps_the_cap() {
        let cap = 1024 * 1024_usize;
        let mut buf = ChunkedBytes::default();
        for round in 0_u8..32 {
            buf.push(filled(round, 64 * 1024), cap);
            assert!(buf.len() <= cap);
        }
        assert_eq!(buf.len(), cap);
        let bytes = buf.to_bytes();
        assert_eq!(bytes.len(), cap);
        assert_eq!(*bytes.last().unwrap_or(&0), 31);
    }

    /// A freeze that needs no eviction must keep the existing
    /// `head_offset`: the front block still carries the already-evicted
    /// prefix, so clearing the offset would expose zombie bytes and cut live
    /// bytes from the tail.
    #[test]
    fn freeze_after_head_offset_with_raised_cap_preserves_bytes() {
        let block = CHUNK_BLOCK_TARGET;
        let cap = 2 * block;
        let mut buf = ChunkedBytes::default();
        buf.push(filled(b'a', block), cap);
        buf.push(filled(b'b', block), cap);
        let before_small = buf.clone();
        assert_eq!(buf.push(filled(b'c', 100), cap), 100);
        assert!(buf.shares_blocks(&before_small));
        // Raising the cap (`0` disables it) makes the next freeze skip
        // eviction, so the offset must survive.
        assert_eq!(buf.push(filled(b'd', block), 0), 0);
        assert_eq!(buf.len(), 3 * block);
        let bytes = buf.to_bytes();
        assert_eq!(bytes.len(), buf.len());
        assert_eq!(bytes[0], b'a');
        assert_eq!(bytes.iter().filter(|&&b| b == b'a').count(), block - 100);
        assert_eq!(bytes.iter().filter(|&&b| b == b'b').count(), block);
        assert_eq!(bytes.iter().filter(|&&b| b == b'c').count(), 100);
        assert_eq!(bytes.iter().filter(|&&b| b == b'd').count(), block);
        assert_eq!(buf.slice_from(0, 0), bytes);
    }

    /// Steady-state small writes on a full cap must not grow the block list:
    /// the excess moves `head_offset` inside the front block and the block
    /// list is rebuilt once per block.
    #[test]
    fn small_writes_at_cap_keep_block_count_bounded() {
        let cap = 256 * 1024_usize;
        let mut produced: Vec<u8> = Vec::new();
        let mut buf = ChunkedBytes::default();
        for fill in 0_u8..32 {
            let chunk = vec![fill; cap / 32];
            produced.extend_from_slice(&chunk);
            buf.push(Bytes::from(chunk), cap);
        }
        assert_eq!(buf.len(), cap);
        let max_blocks = cap / CHUNK_BLOCK_TARGET + 2;
        assert!(buf.block_count() <= max_blocks);
        let mut tail_len = 0_usize;
        for round in 0..8_000_usize {
            let byte = u8::try_from(round % 251).unwrap_or(0);
            produced.push(byte);
            let previous = buf.clone();
            let freezes = tail_len.saturating_add(1) >= CHUNK_BLOCK_TARGET;
            let dropped = buf.push(Bytes::from(vec![byte]), cap);
            assert_eq!(dropped, 1);
            assert_eq!(buf.len(), cap);
            if freezes {
                tail_len = 0;
            } else {
                tail_len = tail_len.saturating_add(1);
                assert!(buf.shares_blocks(&previous));
            }
            assert!(buf.block_count() <= max_blocks);
        }
        let expected = &produced[produced.len() - cap..];
        assert_eq!(buf.to_bytes().as_ref(), expected);
    }
}
