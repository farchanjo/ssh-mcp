//! Outbound DTO surfacing every observable result the rmcp tool wrapper

use crate::domain::command_id::CommandId;
use crate::domain::command_status::CommandStatus;
use bytes::Bytes;

/// Outbound DTO surfacing every observable result the rmcp tool wrapper
/// must render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CancelCommandOutcome {
    /// The command was running when the use case picked it up and was
    /// cancelled successfully.
    Cancelled {
        /// Echo of the targeted command id so the inbound adapter can
        /// render the response without the original DTO.
        command_id: CommandId,
        /// Stdout snapshot at the moment of the cancellation (head-truncated
        /// when [`crate::application::cancel_command_request::CancelCommandRequest::max_output_bytes`] is set).
        stdout: Bytes,
        /// Stderr snapshot at the moment of the cancellation (head-truncated
        /// when [`crate::application::cancel_command_request::CancelCommandRequest::max_output_bytes`] is set).
        stderr: Bytes,
    },
    /// The command was found but had already left the `Running` state.
    /// The use case treats this as a benign no-op (matches v3
    /// `render_cancel_command_noop`).
    NotRunning {
        /// Echo of the targeted command id.
        command_id: CommandId,
        /// Lifecycle state observed by the use case.
        status: CommandStatus,
    },
}
