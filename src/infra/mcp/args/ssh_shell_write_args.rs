//! Arguments for the `ssh_shell_write` MCP tool.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Arguments for the `ssh_shell_write` MCP tool.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SshShellWriteArgs {
    /// `SHELL_ID` returned from `ssh_shell_open`.
    pub shell_id: String,

    /// Bytes to send to the PTY. Append `\n` to submit a typed command.
    /// Use control sequences directly (e.g. `\x03` for Ctrl+C, `\x1b[A`
    /// for arrow up). Prefer `ssh_shell_press` for named keystrokes.
    pub input: String,
}
