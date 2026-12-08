//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::shell_id::ShellId;
use std::time::Duration;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone)]
pub struct ReadShellRequest {
    /// `SHELL_ID` returned from `ssh_shell_open`.
    pub shell_id: ShellId,
    /// Mark the bytes that were rendered as consumed (head-based pagination).
    /// When `true` the use case sets [`crate::application::read_shell_outcome::ReadShellOutcome::bytes_consumed`] to
    /// the rendered length; the production adapter is responsible for
    /// honouring it against the rolling buffer.
    pub clear: bool,
    /// Maximum bytes returned in `data`. `None` defers to the inbound
    /// adapter, which is responsible for clamping against
    /// `output_default_bytes` / `output_bytes_cap`. When the snapshot
    /// exceeds the cap the *head* is dropped (the most recent tail bytes are
    /// preserved), matching v3 `render_output_block` semantics.
    pub max_output_bytes: Option<usize>,
    /// Long-poll fallback. When `true` the use case blocks until
    /// `min_bytes` new bytes arrive, the shell closes, or
    /// [`Self::wait_timeout`] expires. Prefer subscribing to
    /// `shell://<shell_id>/output` for realtime push.
    pub wait: bool,
    /// Maximum time to block when [`Self::wait`] is `true`. `None` falls back
    /// to the v3 default of 30 s. Capped by the inbound adapter before it
    /// constructs this DTO.
    pub wait_timeout: Option<Duration>,
    /// Minimum new bytes to wait for before returning (only with `wait`).
    /// `None` defaults to 1 (any new byte returns). Capped at the resolved
    /// `max_output_bytes` budget. Floor: 1.
    pub min_bytes: Option<usize>,
}
