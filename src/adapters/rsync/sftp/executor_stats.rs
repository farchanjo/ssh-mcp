//! Aggregate counters surfaced once the executor finishes draining the action list.

/// Aggregate counters surfaced once the executor finishes draining the
/// action list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExecutorStats {
    /// Files transferred end-to-end.
    pub files_done: u64,
    /// Files skipped without crossing the wire.
    pub files_skipped: u64,
    /// Files that failed mid-sync.
    pub files_failed: u64,
    /// Files / dirs deleted on the destination.
    pub files_deleted: u64,
    /// Bytes that crossed the wire.
    pub bytes_transferred: u64,
}
