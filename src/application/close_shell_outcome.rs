//! Outcome surfaced to the inbound adapter on a successful tear-down.

use crate::domain::shell_id::ShellId;

/// Outcome surfaced to the inbound adapter on a successful tear-down.
///
/// The id echoes the request so the rmcp tool wrapper can render
/// `SHELL_ID: <id>` without threading the request through the response
/// builder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloseShellOutcome {
    /// Shell that was torn down.
    pub shell_id: ShellId,
}
