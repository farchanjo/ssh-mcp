//! `ssh_exec` started payload.

use schemars::JsonSchema;
use serde::Serialize;
/// `ssh_exec` started payload.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshExecResult {
    /// Discriminator: always `"ssh_exec"`.
    pub tool: String,
    /// Lifecycle status; `"started"` for the async path.
    pub status: String,
    /// Owning session.
    pub session_id: String,
    /// Newly-minted command id.
    pub command_id: String,
    /// Inherited grouping id, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// Successor tool calls advertised to the LLM.
    pub next: Vec<String>,
}
