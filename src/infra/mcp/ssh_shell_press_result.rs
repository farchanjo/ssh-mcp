//! `ssh_shell_press` payload.

use schemars::JsonSchema;
use serde::Serialize;
/// `ssh_shell_press` payload.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshShellPressResult {
    /// Discriminator: always `"ssh_shell_press"`.
    pub tool: String,
    /// Always `"ok"` on the success path.
    pub status: String,
    /// Echoed shell id.
    pub shell_id: String,
    /// Canonical name of the key sent (e.g. `"arrow_up"`, `"enter"`).
    pub key: String,
    /// Modifier list parsed from the request (`"shift"`, `"alt"`,
    /// `"ctrl"`); empty when no modifier was requested.
    pub modifiers: Vec<String>,
    /// Repeat count applied to the keystroke (1..=64).
    pub repeat: u8,
    /// Number of bytes written to the PTY for the entire (modifiers +
    /// key + repeat) expansion.
    pub bytes_sent: usize,
    /// Successor tool calls advertised to the LLM.
    pub next: Vec<String>,
}
