//! Snapshot returned by [`crate::application::rsync_sync::RsyncSyncUseCase::stats`].

use crate::domain::rsync_ids::RsyncId;
use crate::domain::rsync_stats::RsyncStats;
use crate::domain::rsync_status::RsyncStatus;

/// Snapshot returned by [`crate::application::rsync_sync::RsyncSyncUseCase::stats`].
#[derive(Debug, Clone)]
pub struct RsyncStatsSnapshot {
    /// Stable identifier.
    pub rsync_id: RsyncId,
    /// Session status at snapshot time.
    pub status: RsyncStatus,
    /// Atomic counter snapshot.
    pub stats: RsyncStats,
}
