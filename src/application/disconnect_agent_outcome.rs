//! Outbound DTO surfacing the cleanup tally.

use crate::domain::agent_id::AgentId;

/// Outbound DTO surfacing the cleanup tally.
///
/// `commands_cancelled` / `transfers_aborted` count only resources that
/// were still running; terminal rows are removed but already finished, so
/// they would overstate the interruption. `shells_closed` counts every
/// removed shell (shell rows do not outlive their close).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisconnectAgentOutcome {
    /// Echo of the requested agent id so the inbound adapter can render
    /// the response without the original DTO.
    pub agent_id: AgentId,
    /// Number of sessions removed from the repository.
    pub sessions_disconnected: usize,
    /// Number of commands flipped to `Cancelled` and removed.
    pub commands_cancelled: usize,
    /// Number of shells flipped to `Closed` and removed.
    pub shells_closed: usize,
    /// Number of transfers flipped to `Cancelled` and removed.
    pub transfers_aborted: usize,
}
