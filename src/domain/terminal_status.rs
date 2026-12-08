//! Terminal outcome an rsync session can be forced to.

use crate::domain::rsync_status::RsyncStatus;

/// Terminal outcome a session can be forced to.
///
/// The three terminal [`RsyncStatus`] variants only: a non-terminal
/// status is unrepresentable at the [`crate::domain::rsync::RsyncSession::terminate`] call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalStatus {
    /// The sync finished cleanly.
    Completed,
    /// The sync aborted with an error.
    Failed,
    /// The sync was cancelled by the operator.
    Cancelled,
}

impl From<TerminalStatus> for RsyncStatus {
    fn from(outcome: TerminalStatus) -> Self {
        match outcome {
            TerminalStatus::Completed => Self::Completed,
            TerminalStatus::Failed => Self::Failed,
            TerminalStatus::Cancelled => Self::Cancelled,
        }
    }
}
