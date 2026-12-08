//! `ssh_shell_close` payload.

use schemars::JsonSchema;
use serde::Serialize;
/// `ssh_shell_close` payload.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshShellCloseResult {
    /// Discriminator: always `"ssh_shell_close"`.
    pub tool: String,
    /// Always `"ok"` on the success path.
    pub status: String,
    /// Echoed shell id.
    pub shell_id: String,
}
