//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::shell_id::ShellId;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone)]
pub struct CloseShellRequest {
    /// Shell to tear down.
    pub shell_id: ShellId,
}
