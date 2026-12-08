//! Outcome returned by [`crate::application::rsync_sync::RsyncSyncUseCase::execute`] — pinned at session

use crate::application::rsync_transport_picked::RsyncTransportPicked;
use crate::domain::ids::SessionId;
use crate::domain::rsync_ids::RsyncId;

/// Outcome returned by [`crate::application::rsync_sync::RsyncSyncUseCase::execute`] — pinned at session
/// start, before the streaming progress pump kicks in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RsyncStartedOutcome {
    /// Minted rsync session id.
    pub rsync_id: RsyncId,
    /// SSH session that owns the russh channel.
    pub session_id: SessionId,
    /// Transport tier the planner picked.
    pub transport: RsyncTransportPicked,
    /// Files the planner expects to handle (`0` until the first
    /// list-end frame lands).
    pub files_planned: u64,
    /// Bytes the planner expects to handle (`0` until the first
    /// list-end frame lands).
    pub bytes_planned: u64,
}
