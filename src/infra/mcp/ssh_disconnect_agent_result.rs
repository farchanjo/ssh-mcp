//! `ssh_disconnect_agent` payload — bulk-by-agent teardown summary.

use schemars::JsonSchema;
use serde::Serialize;
/// `ssh_disconnect_agent` payload — bulk-by-agent teardown summary.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshDisconnectAgentResult {
    /// Discriminator: always `"ssh_disconnect_agent"`.
    pub tool: String,
    /// Always `"ok"` on the success path.
    pub status: String,
    /// Echoed agent id.
    pub agent_id: String,
    /// Number of sessions closed.
    pub sessions_closed: usize,
    /// Number of async commands cancelled.
    pub commands_cancelled: usize,
    /// Number of interactive shells closed.
    pub shells_closed: usize,
    /// Number of in-flight transfers aborted.
    pub transfers_aborted: usize,
}
