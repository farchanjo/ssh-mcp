//! One-shot result of a synchronous SSH command.

use bytes::Bytes;

/// One-shot result of a synchronous SSH command (no streaming).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutcome {
    /// Captured exit code (`None` when the command did not yield a status).
    pub exit_code: Option<i32>,
    /// Concatenated stdout bytes.
    pub stdout: Bytes,
    /// Concatenated stderr bytes.
    pub stderr: Bytes,
    /// Whether the command exited because the configured timeout fired.
    pub timed_out: bool,
}
