//! Outbound DTO surfacing the freshly opened shell entity together with

use crate::domain::agent_id::AgentId;
use crate::domain::ids::SessionId;
use crate::domain::shell::ShellEntity;

/// Outbound DTO surfacing the freshly opened shell entity together with
/// the metadata the rmcp tool wrapper renders on the success block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenShellOutcome {
    /// Newly persisted shell entity.
    pub shell: ShellEntity,
    /// Owning session.
    pub session_id: SessionId,
    /// Agent grouping inherited from the session, if any.
    pub agent_id: Option<AgentId>,
}
