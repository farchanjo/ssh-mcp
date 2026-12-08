//! `ssh_shell_write` payload.

use schemars::JsonSchema;
use serde::Serialize;
/// `ssh_shell_write` payload.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshShellWriteResult {
    /// Discriminator: always `"ssh_shell_write"`.
    pub tool: String,
    /// Always `"ok"` on the success path.
    pub status: String,
    /// Echoed shell id.
    pub shell_id: String,
    /// Number of bytes written to the PTY.
    pub bytes_sent: usize,
    /// Successor tool calls advertised to the LLM.
    pub next: Vec<String>,
}
