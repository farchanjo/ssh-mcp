//! `ssh_exec_output` payload.

use schemars::JsonSchema;
use serde::Serialize;
/// `ssh_exec_output` payload.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshExecOutputResult {
    /// Discriminator: always `"ssh_exec_output"`.
    pub tool: String,
    /// One of `"running"`, `"completed"`, `"timeout"`, `"cancelled"`,
    /// `"failed"`.
    pub status: String,
    /// Echoed command id.
    pub command_id: String,
    /// Captured exit code; only set when `status = "completed"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// Stdout snapshot (head-truncated to 16 KiB).
    pub stdout: String,
    /// Stderr snapshot (head-truncated to 16 KiB).
    pub stderr: String,
    /// `true` when the snapshot dropped trailing stdout bytes.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    pub stdout_truncated: bool,
    /// `true` when the snapshot dropped trailing stderr bytes.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    pub stderr_truncated: bool,
    /// `true` when the command exited because the configured timeout
    /// fired.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    pub timed_out: bool,
    /// Optional error string set when the command failed before producing
    /// an exit status.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Successor tool calls advertised to the LLM (only set while
    /// `status = "running"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<Vec<String>>,
}
