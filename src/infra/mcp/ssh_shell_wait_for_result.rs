//! `ssh_shell_wait_for` payload — pattern-gated PTY snapshot.

use schemars::JsonSchema;
use serde::Serialize;
/// `ssh_shell_wait_for` payload — pattern-gated PTY snapshot.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshShellWaitForResult {
    /// Discriminator: always `"ssh_shell_wait_for"`.
    pub tool: String,
    /// One of `"matched"`, `"timeout"`, `"closed"`.
    pub status: String,
    /// Echoed shell id.
    pub shell_id: String,
    /// Pattern that matched (only set on `"matched"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_pattern: Option<String>,
    /// Buffer slice rendered into the response (head-truncated to 16
    /// KiB).
    pub stdout: String,
    /// Number of bytes returned in [`Self::stdout`].
    pub bytes_returned: usize,
    /// Successor tool calls advertised to the LLM (only set on
    /// `"matched"` / `"timeout"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<Vec<String>>,
}
