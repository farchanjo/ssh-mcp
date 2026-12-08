//! `ssh_disconnect` payload — single-session teardown summary.

use schemars::JsonSchema;
use serde::Serialize;
/// `ssh_disconnect` payload — single-session teardown summary.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshDisconnectResult {
    /// Discriminator: always `"ssh_disconnect"`.
    pub tool: String,
    /// Always `"ok"` on the success path.
    pub status: String,
    /// Echoed session id.
    pub session_id: String,
    /// Number of async commands cancelled by the disconnect.
    pub commands_cancelled: usize,
    /// Number of interactive shells closed by the disconnect.
    pub shells_closed: usize,
    /// Number of in-flight transfers aborted by the disconnect.
    pub transfers_aborted: usize,
}
