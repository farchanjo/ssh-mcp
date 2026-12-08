//! `ssh_shell_read` payload.

use schemars::JsonSchema;
use serde::Serialize;
/// `ssh_shell_read` payload.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshShellReadResult {
    /// Discriminator: always `"ssh_shell_read"`.
    pub tool: String,
    /// One of `"open"`, `"closed"`, `"timeout"`.
    pub status: String,
    /// Echoed shell id.
    pub shell_id: String,
    /// Buffer slice rendered into the response.
    pub stdout: String,
    /// Number of bytes returned in [`Self::stdout`].
    pub bytes_returned: usize,
    /// Total bytes the buffer held at snapshot time.
    pub buffer_size_at_snapshot: usize,
    /// `true` when the buffer was drained as part of the read.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    pub cleared: bool,
    /// `true` when the snapshot dropped leading bytes.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    pub truncated: bool,
}
