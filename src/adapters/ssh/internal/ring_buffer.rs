//! Lightweight rolling buffer holding the most recent N bytes (head-truncated).

use crate::adapters::ssh::internal::chunked::ChunkedBytes;
use bytes::Bytes;
/// Lightweight rolling buffer holding the most recent N bytes (head-truncated).
///
/// Cloning is cheap: the frozen chunks are behind one `Arc` and the active
/// tail is reference-counted. Readers obtain a consistent view via
/// `RunningShell::history.load_full()` without locking.
#[derive(Debug, Clone, Default)]
pub struct RingBuffer {
    /// Current contents of the rolling buffer.
    pub data: ChunkedBytes,
}

impl RingBuffer {
    /// Current buffer length in bytes.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.data.len()
    }

    /// Whether the buffer holds no bytes.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Flatten the buffer into a single `Bytes`.
    #[must_use]
    pub fn to_bytes(&self) -> Bytes {
        self.data.to_bytes()
    }

    /// Copy the bytes at `start..`, at most `max` (`0` returns the tail).
    #[must_use]
    pub fn slice_from(&self, start: u64, max: usize) -> Bytes {
        self.data.slice_from(start, max)
    }
}
