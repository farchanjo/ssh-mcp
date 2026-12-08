//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::command_id::CommandId;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancelCommandRequest {
    /// Identifier of the command targeted by the cancellation.
    pub command_id: CommandId,
    /// Optional caller-supplied byte budget. When `Some(n)` each output
    /// stream is head-truncated to its trailing `n` bytes before being
    /// returned in [`crate::application::cancel_command_outcome::CancelCommandOutcome::Cancelled`]. `None` returns
    /// the full snapshot.
    pub max_output_bytes: Option<usize>,
}
