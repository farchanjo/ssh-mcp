//! Information about a single async command. Stored in the v3 command storage.

use crate::adapters::ssh::internal::async_command_status::AsyncCommandStatus;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Information about a single async command. Stored in the v3 command
/// storage and rendered into `ssh_commands` markdown.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AsyncCommandInfo {
    /// Unique identifier for this command
    pub command_id: String,
    /// Session ID where the command is running
    pub session_id: String,
    /// The command being executed
    pub command: String,
    /// Current status of the command
    pub status: AsyncCommandStatus,
    /// When the command was started (RFC3339 format)
    pub started_at: String,
}
