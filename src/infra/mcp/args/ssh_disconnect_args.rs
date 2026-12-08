//! Arguments for the `ssh_disconnect` MCP tool.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Arguments for the `ssh_disconnect` MCP tool.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SshDisconnectArgs {
    /// `SESSION_ID` returned from `ssh_connect`.
    pub session_id: String,
}
