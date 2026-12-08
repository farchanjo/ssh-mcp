//! Outcome surfaced to the inbound adapter on a successful tear-down.

use crate::domain::ids::SessionId;

/// Outcome surfaced to the inbound adapter on a successful tear-down.
///
/// Counts are exposed so the rmcp tool wrapper can render
/// `COMMANDS_CANCELLED: N`, `SHELLS_CLOSED: N`, `TRANSFERS_ABORTED: N`
/// lines for operator visibility — the v3 wrapper logs equivalent counts via
/// `tracing::info!`, but emitting them as part of the outcome lets clients
/// reason about the cleanup without scraping logs.
///
/// `commands_cancelled` / `transfers_aborted` count only resources that
/// were still running. Terminal rows are removed alongside but had
/// already finished, so counting them would overstate the interruption.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisconnectOutcome {
    /// Session that was torn down.
    pub session_id: SessionId,
    /// Number of running async commands cancelled by the orchestration.
    pub commands_cancelled: usize,
    /// Number of interactive shells closed by the orchestration.
    pub shells_closed: usize,
    /// Number of in-flight transfers aborted by the orchestration.
    pub transfers_aborted: usize,
}
