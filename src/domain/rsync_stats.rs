//! Final or in-flight rsync aggregate counters.

use serde::{Deserialize, Serialize};

/// Final or in-flight aggregate counters. Every field is monotonic
/// non-decreasing during a session — the transport never adjusts a
/// counter downward.
///
/// Lives in the domain layer because both the use-case state machine
/// and the transport-layer push-event projection ride this same
/// shape; keeping it under `domain::rsync` lets every other module
/// re-export it via a single canonical path.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RsyncStats {
    /// Files the sync planned to handle (file-list size).
    pub files_total: u64,
    /// Files the sync actually finished (success or skip).
    pub files_done: u64,
    /// Bytes the sync planned to handle (sum of source file sizes).
    pub bytes_total: u64,
    /// Bytes that crossed the wire after delta-sync.
    pub bytes_transferred: u64,
    /// Bytes the delta algorithm (or size+mtime match) avoided.
    pub bytes_skipped: u64,
    /// Files removed by `--delete`.
    pub files_deleted: u64,
    /// Files that hit a per-file error.
    pub files_failed: u64,
}

impl RsyncStats {
    /// Build a fresh zeroed stats instance — the canonical "session
    /// has not started" snapshot the host loads into the
    /// `RsyncSession` aggregate at session-open time.
    #[must_use]
    pub const fn zero() -> Self {
        Self {
            files_total: 0,
            files_done: 0,
            bytes_total: 0,
            bytes_transferred: 0,
            bytes_skipped: 0,
            files_deleted: 0,
            files_failed: 0,
        }
    }

    /// Bandwidth-savings ratio expressed as permille (`0..=1000`),
    /// `bytes_skipped * 1000 / bytes_total`. Uses integer arithmetic
    /// so the workspace `as_conversions` lint stays happy. Returns
    /// `0` when `bytes_total == 0` to avoid divide-by-zero. Saturates
    /// to `u32::MAX` on the (degenerate) overflow path.
    #[must_use]
    pub fn savings_permille(self) -> u32 {
        if self.bytes_total == 0 {
            return 0;
        }
        let scaled = self.bytes_skipped.saturating_mul(1000_u64) / self.bytes_total;
        u32::try_from(scaled).unwrap_or(u32::MAX)
    }
}
