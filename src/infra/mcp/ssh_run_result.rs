//! `ssh_run` payload — surfaces the resolved session id, the captured exit code and truncated output.

use schemars::JsonSchema;
use serde::Serialize;
/// `ssh_run` payload — surfaces the resolved session id, the captured
/// exit code, and the truncated stdout/stderr blocks.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the four bool fields each describe a distinct observable: disconnected = lifecycle, stdout_truncated/stderr_truncated = output integrity, timed_out = wait budget; collapsing them hurts the wire schema"
)]
pub struct SshRunResult {
    /// Discriminator: always `"ssh_run"`.
    pub tool: String,
    /// One of `"completed"`, `"timeout"`, `"failed"`, `"cancelled"`.
    pub status: String,
    /// Resolved session id (newly minted or reused).
    pub session_id: String,
    /// Newly minted command id.
    pub command_id: String,
    /// `true` when the session was disconnected after the command
    /// finished (default), `false` when the caller opted to keep the
    /// session alive for follow-up calls.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    pub disconnected: bool,
    /// Captured exit code; `None` for terminal states other than
    /// `"completed"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// Stdout snapshot.
    pub stdout: String,
    /// Stderr snapshot.
    pub stderr: String,
    /// `true` when the snapshot dropped trailing stdout bytes.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    pub stdout_truncated: bool,
    /// `true` when the snapshot dropped trailing stderr bytes.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    pub stderr_truncated: bool,
    /// `true` when the wait budget fired before completion.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    pub timed_out: bool,
    /// Optional error description set when the command failed before
    /// producing an exit status.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}
