//! One per-file outcome the transport reports back to the aggregate.

/// One per-file outcome the transport reports back to the aggregate.
///
/// Kept in the domain layer so a caller states the event instead of
/// the counter arithmetic; `crate::domain::rsync_counters::RsyncCounters::record` owns the
/// `AcqRel` increments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileOutcome {
    /// The file completed. `bytes_transferred` / `bytes_skipped` are
    /// the per-file deltas; both may be zero for a size+mtime skip
    /// and the outcome still counts the file as done.
    Done {
        /// Bytes that crossed the wire for this file.
        bytes_transferred: u64,
        /// Bytes the delta algorithm avoided for this file.
        bytes_skipped: u64,
    },
    /// The file was removed by `--delete`.
    Deleted,
    /// The file hit a per-file error (the sync continues).
    Failed,
}
