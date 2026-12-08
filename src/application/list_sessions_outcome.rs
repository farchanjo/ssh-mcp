//! Outbound DTO surfacing every observable result the rmcp tool wrapper must

use crate::domain::ids::SessionId;
use crate::domain::session::SessionEntity;

/// Outbound DTO surfacing every observable result the rmcp tool wrapper must
/// render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListSessionsOutcome {
    /// Healthy sessions ordered newest first, truncated to `max_items`.
    pub healthy: Vec<SessionEntity>,
    /// Ids of sessions removed during the probe because the SSH layer
    /// reported them as dead.
    pub removed_dead: Vec<SessionId>,
    /// Total healthy count **before** the `max_items` truncation. Allows the
    /// caller to render a "showing N of M" hint without losing the unbounded
    /// figure.
    pub total: usize,
}
