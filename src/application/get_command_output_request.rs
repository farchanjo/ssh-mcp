//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::command_id::CommandId;
use std::time::Duration;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone)]
pub struct GetCommandOutputRequest {
    /// `COMMAND_ID` returned from `ssh_exec`.
    pub command_id: CommandId,
    /// `true` to block until the command leaves
    /// [`crate::domain::command_status::CommandStatus::Running`] or [`Self::wait_timeout`] elapses.
    pub wait: bool,
    /// Maximum time to block when [`Self::wait`] is `true`. `None` falls back
    /// to the v3 default of 30 s. Capped at 300 s by the inbound adapter
    /// before it constructs this DTO.
    pub wait_timeout: Option<Duration>,
    /// Maximum bytes returned in `stdout` / `stderr`. `None` defers to the
    /// inbound adapter, which is responsible for clamping against
    /// `SSH_MCP_OUTPUT_DEFAULT_BYTES` / `SSH_MCP_OUTPUT_MAX_BYTES_CAP`. When
    /// the snapshot exceeds the cap the *head* is dropped (the most recent
    /// tail bytes are preserved), matching v3 `render_output_block` semantics.
    pub max_output_bytes: Option<usize>,
}
