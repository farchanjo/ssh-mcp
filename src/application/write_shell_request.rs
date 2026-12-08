//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::shell_id::ShellId;
use bytes::Bytes;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone)]
pub struct WriteShellRequest {
    /// Target shell.
    pub shell_id: ShellId,
    /// Bytes to forward to the PTY writer task.
    pub bytes: Bytes,
}
