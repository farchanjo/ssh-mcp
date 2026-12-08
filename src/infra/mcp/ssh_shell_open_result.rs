//! `ssh_shell_open` payload.

use schemars::JsonSchema;
use serde::Serialize;
/// `ssh_shell_open` payload.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshShellOpenResult {
    /// Discriminator: always `"ssh_shell_open"`.
    pub tool: String,
    /// Always `"ok"` on the success path.
    pub status: String,
    /// Owning session.
    pub session_id: String,
    /// Newly-minted shell id.
    pub shell_id: String,
    /// Negotiated `TERM` value (e.g. `"xterm"`).
    pub term: String,
    /// Negotiated terminal column count.
    pub cols: u16,
    /// Negotiated terminal row count.
    pub rows: u16,
    /// Inherited grouping id, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// UTF-8 lossy snapshot of any stdout the PTY emitted within the
    /// initial peek budget. Omitted when the peek returned empty.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initial_buffer: Option<String>,
    /// Successor tool calls advertised to the LLM.
    pub next: Vec<String>,
}
