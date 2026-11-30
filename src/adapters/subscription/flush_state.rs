//! Pending-work gate shared by the per-resource debouncer arms.
//!
//! One value per resource carries the dirty flag and the byte counter a
//! broadcast consumes. Producers set the flag with `Release` before they add
//! bytes; a consumer swaps the flag with `AcqRel` and the counter with
//! `Relaxed`, so a consumer that observes the cleared flag also observes the
//! counter. The counter alone is a coalescing hint: an increment lost against
//! a concurrent swap lands in the next window, and the flag keeps a
//! zero-byte wakeup deliverable.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Dirty flag plus pending byte count of one resource.
#[derive(Debug, Default)]
pub struct FlushState {
    /// Bytes recorded since the last [`Self::take`].
    pub bytes: AtomicUsize,
    /// `true` while a wakeup has not been served yet.
    pub dirty: AtomicBool,
}

impl FlushState {
    /// Build a clean state.
    pub const fn new() -> Self {
        Self {
            bytes: AtomicUsize::new(0),
            dirty: AtomicBool::new(false),
        }
    }

    /// Mark the resource dirty without adding bytes.
    pub fn mark_dirty(&self) {
        self.dirty.store(true, Ordering::Release);
    }

    /// Mark the resource dirty and add `n` bytes. Returns the previous count.
    pub fn add(&self, n: usize) -> usize {
        self.mark_dirty();
        self.bytes.fetch_add(n, Ordering::Relaxed)
    }

    /// Swap the state clean and report `(dirty, bytes)`.
    ///
    /// `dirty == false && bytes == 0` means there is nothing to deliver.
    pub fn take(&self) -> (bool, usize) {
        let dirty = self.dirty.swap(false, Ordering::AcqRel);
        let bytes = self.bytes.swap(0, Ordering::Relaxed);
        (dirty, bytes)
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "tests use unwrap for brevity per AGENTS.md test policy"
)]
mod tests {
    use std::sync::Arc;

    use super::FlushState;

    #[test]
    fn take_reports_nothing_on_a_clean_state() {
        let state = FlushState::new();
        assert_eq!(state.take(), (false, 0));
    }

    #[test]
    fn add_accumulates_and_marks_dirty() {
        let state = FlushState::new();
        assert_eq!(state.add(10), 0);
        assert_eq!(state.add(5), 10);
        assert_eq!(state.take(), (true, 15));
        assert_eq!(state.take(), (false, 0));
    }

    #[test]
    fn zero_add_still_marks_dirty() {
        let state = FlushState::new();
        assert_eq!(state.add(0), 0);
        assert_eq!(state.take(), (true, 0));
    }

    #[test]
    fn mark_dirty_alone_is_pending_work() {
        let state = FlushState::new();
        state.mark_dirty();
        assert_eq!(state.take(), (true, 0));
    }

    #[test]
    fn concurrent_take_and_add_lose_no_byte() {
        const WRITES: usize = 10_000;
        let state = Arc::new(FlushState::new());
        let writer_state = Arc::clone(&state);
        let writer = std::thread::spawn(move || {
            for _ in 0..WRITES {
                writer_state.add(1);
            }
        });
        let mut collected = 0_usize;
        let mut writer_done = false;
        loop {
            let (dirty, bytes) = state.take();
            collected += bytes;
            if !dirty && bytes == 0 && writer_done {
                break;
            }
            writer_done = writer_done || writer.is_finished();
        }
        writer.join().unwrap();
        let (dirty, tail) = state.take();
        assert_eq!((dirty, tail), (false, 0));
        assert_eq!(collected, WRITES);
    }
}
