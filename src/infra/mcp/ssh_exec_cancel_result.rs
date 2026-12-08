//! `ssh_exec_cancel` payload — covers both the `ok` path and the `noop` path.

use schemars::JsonSchema;
use serde::Serialize;
/// `ssh_exec_cancel` payload — covers both the `ok` path
/// (cancelled with partial stdout/stderr capture) and the `noop` path
/// (command already terminal).
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshExecCancelResult {
    /// Discriminator: always `"ssh_exec_cancel"`.
    pub tool: String,
    /// `"ok"` when the command was running and got cancelled, `"noop"`
    /// when the command had already reached a terminal state.
    pub status: String,
    /// Echoed command id.
    pub command_id: String,
    /// Stdout snapshot at cancellation time (head-truncated). Absent on
    /// the `"noop"` branch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stdout: Option<String>,
    /// Stderr snapshot at cancellation time (head-truncated). Absent on
    /// the `"noop"` branch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stderr: Option<String>,
    /// `true` when the stdout snapshot dropped trailing bytes. Absent on
    /// the `"noop"` branch.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stdout_truncated: Option<bool>,
    /// `true` when the stderr snapshot dropped trailing bytes. Absent on
    /// the `"noop"` branch.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stderr_truncated: Option<bool>,
    /// Status of the command at the moment the cancel arrived; only set
    /// on the `"noop"` branch (one of `"running"`, `"completed"`,
    /// `"cancelled"`, `"failed"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}
