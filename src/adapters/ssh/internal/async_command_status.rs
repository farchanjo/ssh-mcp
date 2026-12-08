//! Status of an async command execution.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt;
/// Status of an async command execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AsyncCommandStatus {
    /// Command is currently running
    Running,
    /// Command has completed (check `exit_code`)
    Completed,
    /// Command was cancelled by user
    Cancelled,
    /// Command failed to start (check error field)
    Failed,
}

impl fmt::Display for AsyncCommandStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Running => write!(f, "running"),
            Self::Completed => write!(f, "completed"),
            Self::Cancelled => write!(f, "cancelled"),
            Self::Failed => write!(f, "failed"),
        }
    }
}
