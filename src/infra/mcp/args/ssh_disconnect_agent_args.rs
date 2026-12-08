//! Arguments for the `ssh_disconnect_agent` MCP tool.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Arguments for the `ssh_disconnect_agent` MCP tool.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SshDisconnectAgentArgs {
    /// `AGENT_ID` returned from `ssh_connect`. All sessions owned by
    /// this agent are disconnected; sessions owned by other agents are
    /// not affected.
    pub agent_id: String,
}
