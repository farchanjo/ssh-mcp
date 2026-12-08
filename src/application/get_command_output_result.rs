//! Outbound DTO surfacing every observable result the rmcp tool wrapper

use crate::domain::command_id::CommandId;
use crate::domain::command_status::CommandStatus;
use bytes::Bytes;

/// Outbound DTO surfacing every observable result the rmcp tool wrapper
/// must render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetCommandOutputResult {
    /// Echoed back so the caller can correlate without recreating the request.
    pub command_id: CommandId,
    /// Final lifecycle state observed at snapshot time.
    pub status: CommandStatus,
    /// Stdout bytes, head-truncated to [`crate::application::get_command_output_request::GetCommandOutputRequest::max_output_bytes`]
    /// when set.
    pub stdout: Bytes,
    /// Stderr bytes, head-truncated under the same rule.
    pub stderr: Bytes,
    /// Captured exit code (set when [`Self::status`] is
    /// [`CommandStatus::Completed`]).
    pub exit_code: Option<i32>,
    /// Optional error string set when the command failed before producing an
    /// exit status. The current `CommandEntity` does not carry this field, so
    /// it is `None` until the domain model grows it; preserved here so the
    /// inbound adapter rendering is forward-compatible without another DTO
    /// churn.
    pub error: Option<String>,
    /// `true` when the command exited because the configured timeout fired.
    /// Mirrors v3's `timed_out` boolean.
    pub timed_out: bool,
    /// Latest sequence number from the output stream snapshot. Lets clients
    /// correlate this snapshot with subsequent `resources/read` cursor pages.
    pub last_seq: u64,
}
