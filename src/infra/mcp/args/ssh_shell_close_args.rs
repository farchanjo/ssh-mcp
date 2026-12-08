//! Arguments for the `ssh_shell_close` MCP tool.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Arguments for the `ssh_shell_close` MCP tool.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SshShellCloseArgs {
    /// `SHELL_ID` returned from `ssh_shell_open`.
    pub shell_id: String,
}
