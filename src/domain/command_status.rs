//! Lifecycle states of an async command.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Lifecycle states of an async command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandStatus {
    /// Command is currently executing.
    Running,
    /// Command finished, exit code captured.
    Completed,
    /// Command was cancelled by the operator.
    Cancelled,
    /// Command failed before producing an exit status.
    Failed,
}

impl fmt::Display for CommandStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Running => f.write_str("running"),
            Self::Completed => f.write_str("completed"),
            Self::Cancelled => f.write_str("cancelled"),
            Self::Failed => f.write_str("failed"),
        }
    }
}

impl CommandStatus {
    /// Returns `true` when the command has reached a terminal state
    /// (`Completed`, `Cancelled`, or `Failed`).
    ///
    /// Used by use cases that need to tolerate adapter-side teardown of
    /// the SSH-internal record after the lifecycle has settled — for
    /// example, [`crate::application::get_command_output::GetCommandOutputUseCase`]
    /// treats a [`crate::domain::error::DomainError::CommandNotFound`]
    /// from `snapshot_command` as benign when the entity itself is in a
    /// terminal state.
    #[must_use]
    pub const fn is_terminal(&self) -> bool {
        matches!(self, Self::Completed | Self::Cancelled | Self::Failed)
    }
}

#[cfg(test)]
mod tests {
    use super::CommandStatus;

    #[test]
    fn command_status_display_matches_serde() {
        assert_eq!(CommandStatus::Running.to_string(), "running");
        assert_eq!(CommandStatus::Completed.to_string(), "completed");
        assert_eq!(CommandStatus::Cancelled.to_string(), "cancelled");
        assert_eq!(CommandStatus::Failed.to_string(), "failed");
    }

    #[test]
    fn command_status_is_terminal_only_for_settled_states() {
        assert!(!CommandStatus::Running.is_terminal());
        assert!(CommandStatus::Completed.is_terminal());
        assert!(CommandStatus::Cancelled.is_terminal());
        assert!(CommandStatus::Failed.is_terminal());
    }
}
