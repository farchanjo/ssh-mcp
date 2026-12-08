//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::ids::SessionId;
use crate::domain::lifecycle_policy::LifecyclePolicy;
use std::time::Duration;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone)]
pub struct ExecuteRequest {
    /// Session that hosts the spawned channel.
    pub session_id: SessionId,
    /// Verbatim shell command line.
    pub command: String,
    /// Optional override for the per-command timeout. Falls back to
    /// [`crate::ports::config::ConfigPort::command_timeout`] when absent.
    pub timeout: Option<Duration>,
    /// Whether the channel must allocate a PTY.
    pub use_pty: bool,
    /// v5 Phase 3 — optional lifecycle policy override.
    pub lifecycle_policy: Option<LifecyclePolicy>,
}
