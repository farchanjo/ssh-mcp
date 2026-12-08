//! Outbound DTO surfacing the freshly minted command id and the metadata

use crate::domain::agent_id::AgentId;
use crate::domain::command_id::CommandId;
use crate::domain::ids::SessionId;

/// Outbound DTO surfacing the freshly minted command id and the metadata
/// the rmcp tool wrapper renders on the success block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecuteOutcome {
    /// Command id minted by [`crate::ports::id_generator::IdGeneratorPort::new_command_id`].
    pub command_id: CommandId,
    /// Owning session.
    pub session_id: SessionId,
    /// Agent grouping inherited from the session, if any.
    pub agent_id: Option<AgentId>,
    /// RFC 3339 wall-clock timestamp the command was started.
    pub started_at: String,
}
