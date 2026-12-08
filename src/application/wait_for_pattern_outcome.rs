//! Outbound DTO surfacing every observable result the rmcp tool wrapper

use crate::application::wait_for_pattern_status::WaitForPatternStatus;
use crate::domain::shell_id::ShellId;
use bytes::Bytes;

/// Outbound DTO surfacing every observable result the rmcp tool wrapper
/// must render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitForPatternOutcome {
    /// Echoed back so the caller can correlate without recreating the request.
    pub shell_id: ShellId,
    /// Final status reached by the wait loop.
    pub status: WaitForPatternStatus,
    /// The pattern that matched, when [`Self::status`] is
    /// [`WaitForPatternStatus::Matched`]. `None` for `Timeout`/`Closed`.
    pub matched_pattern: Option<String>,
    /// Buffer window observed at return time. Truncated according to
    /// [`crate::application::wait_for_pattern_request::WaitForPatternRequest::max_output_bytes`] (tail-preserving).
    pub data: Bytes,
    /// Latest sequence number from the output stream snapshot. Lets clients
    /// correlate this snapshot with subsequent `resources/read` cursor pages.
    pub last_seq: u64,
    /// Echo of [`crate::application::wait_for_pattern_request::WaitForPatternRequest::max_output_bytes`]. The render layer
    /// caps its output block at this value (falling back to a 16 KiB default
    /// only when the caller omitted the argument) so it never re-truncates
    /// below the budget the caller explicitly asked for.
    pub max_output_bytes: Option<usize>,
}
