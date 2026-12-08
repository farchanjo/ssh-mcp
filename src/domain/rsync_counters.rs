//! Atomic progress counters of an rsync sync session.
//!
//! Every counter is an [`AtomicU64`] so progress reads from a subscriber
//! lane never block the producer that just emitted a delta token. The
//! enclosing [`crate::domain::rsync::RsyncSession`] owns the status byte
//! and the identity; this type owns the counter block, its increment
//! rules and the [`crate::domain::rsync_stats::RsyncStats`] snapshot.

use crate::domain::file_outcome::FileOutcome;
use crate::domain::rsync_stats::RsyncStats;
use std::sync::atomic::{AtomicU64, Ordering};

/// Progress counters of one rsync sync session.
///
/// The increments wrap modulo `u64::MAX + 1`: a pathologically wrong
/// agent can wrap a counter past `u64::MAX`. Every read in
/// [`Self::snapshot`] is `Acquire` so a subscriber that sees an updated
/// `bytes_transferred` is guaranteed to see the matching `files_done` /
/// `files_total` writes from the same producer thread (the producer
/// publishes counters with `Release`).
#[derive(Debug)]
pub struct RsyncCounters {
    /// Bytes the agent reports as having crossed the wire after
    /// delta-sync.
    bytes_transferred: AtomicU64,
    /// Bytes the delta algorithm avoided.
    bytes_skipped: AtomicU64,
    /// Files the sync has finished (success or skip).
    files_done: AtomicU64,
    /// Files the planner expected to handle.
    files_total: AtomicU64,
    /// Bytes the planner expected to handle.
    bytes_total: AtomicU64,
    /// Bytes deleted by `--delete`. Only populated when the request
    /// asked for `--delete`.
    files_deleted: AtomicU64,
    /// Files that hit a per-file error.
    files_failed: AtomicU64,
}

impl RsyncCounters {
    /// Build a zeroed counter block.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes_transferred: AtomicU64::new(0),
            bytes_skipped: AtomicU64::new(0),
            files_done: AtomicU64::new(0),
            files_total: AtomicU64::new(0),
            bytes_total: AtomicU64::new(0),
            files_deleted: AtomicU64::new(0),
            files_failed: AtomicU64::new(0),
        }
    }

    /// Seed the planner's expected file and byte totals. Called at the
    /// end of the file-list phase. Idempotent: subsequent calls
    /// overwrite, so a re-probe on a retried session converges on the
    /// new planner output. Both stores are `Release`, matching the
    /// `Acquire` loads in [`Self::snapshot`].
    pub fn plan_totals(&self, files: u64, bytes: u64) {
        self.files_total.store(files, Ordering::Release);
        self.bytes_total.store(bytes, Ordering::Release);
    }

    /// Record one file outcome. `Done` adds the transferred and
    /// skipped byte deltas and counts the file as done; `Deleted`
    /// counts a `--delete` removal; `Failed` counts a per-file error.
    /// Every increment is `AcqRel`.
    pub fn record(&self, outcome: FileOutcome) {
        match outcome {
            FileOutcome::Done {
                bytes_transferred,
                bytes_skipped,
            } => {
                self.bytes_transferred
                    .fetch_add(bytes_transferred, Ordering::AcqRel);
                self.bytes_skipped
                    .fetch_add(bytes_skipped, Ordering::AcqRel);
                self.files_done.fetch_add(1, Ordering::AcqRel);
            }
            FileOutcome::Deleted => {
                self.files_deleted.fetch_add(1, Ordering::AcqRel);
            }
            FileOutcome::Failed => {
                self.files_failed.fetch_add(1, Ordering::AcqRel);
            }
        }
    }

    /// Build a [`RsyncStats`] snapshot from the live atomic counters.
    #[must_use]
    pub fn snapshot(&self) -> RsyncStats {
        RsyncStats {
            files_total: self.files_total.load(Ordering::Acquire),
            files_done: self.files_done.load(Ordering::Acquire),
            bytes_total: self.bytes_total.load(Ordering::Acquire),
            bytes_transferred: self.bytes_transferred.load(Ordering::Acquire),
            bytes_skipped: self.bytes_skipped.load(Ordering::Acquire),
            files_deleted: self.files_deleted.load(Ordering::Acquire),
            files_failed: self.files_failed.load(Ordering::Acquire),
        }
    }
}

impl Default for RsyncCounters {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::RsyncCounters;

    #[test]
    fn fresh_counters_snapshot_zero() {
        let stats = RsyncCounters::default().snapshot();
        assert_eq!(stats.files_total, 0);
        assert_eq!(stats.files_done, 0);
        assert_eq!(stats.bytes_total, 0);
        assert_eq!(stats.bytes_transferred, 0);
        assert_eq!(stats.bytes_skipped, 0);
        assert_eq!(stats.files_deleted, 0);
        assert_eq!(stats.files_failed, 0);
    }
}
