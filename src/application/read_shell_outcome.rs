//! Outbound DTO surfacing every observable result the rmcp tool wrapper

use crate::application::read_shell_status::ReadShellStatus;
use crate::domain::shell_id::ShellId;
use bytes::Bytes;

/// Outbound DTO surfacing every observable result the rmcp tool wrapper
/// must render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadShellOutcome {
    /// Echoed back so the caller can correlate without recreating the
    /// request.
    pub shell_id: ShellId,
    /// Final lifecycle state observed at snapshot time.
    pub status: ReadShellStatus,
    /// Buffered bytes, head-truncated to
    /// [`crate::application::read_shell_request::ReadShellRequest::max_output_bytes`] when set.
    pub data: Bytes,
    /// Latest sequence number from the output stream snapshot. Lets clients
    /// correlate this snapshot with subsequent `resources/read` cursor pages.
    pub last_seq: u64,
    /// Number of bytes the inbound adapter should treat as consumed (and
    /// drain from the head of the rolling buffer). `0` when `clear=false`
    /// or when the rendered window was empty.
    pub bytes_consumed: usize,
    /// Echo of [`crate::application::read_shell_request::ReadShellRequest::max_output_bytes`]. The render layer
    /// caps its output block at this value (falling back to a 16 KiB
    /// default only when the caller omitted the argument) so it never
    /// re-truncates below the budget the caller explicitly asked for.
    pub max_output_bytes: Option<usize>,
}
