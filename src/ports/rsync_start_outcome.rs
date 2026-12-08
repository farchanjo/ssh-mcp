//! Outcome from a transport session start.

use crate::domain::rsync_ids::RsyncId;

/// Outcome from [`crate::ports::rsync_transport::LocalRsyncTransportPort::start_session`].
///
/// Carries the minted [`RsyncId`] plus the transport tier the planner
/// picked (`Wire` vs `Sftp`) so the use case can stamp the
/// `SessionStarted` push event with the right transport.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RsyncStartOutcome {
    /// Stable identifier for the session.
    pub rsync_id: RsyncId,
    /// `true` when the planner picked the wire-compat tier.
    pub wire_transport: bool,
}
