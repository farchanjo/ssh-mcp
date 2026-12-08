//! Outbound DTO surfacing every observable result the rmcp tool wrapper

use crate::domain::agent_id::AgentId;
use crate::domain::ids::SessionId;
use crate::domain::transfer_id::TransferId;

/// Outbound DTO surfacing every observable result the rmcp tool wrapper
/// must render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadOutcome {
    /// Freshly minted transfer id.
    pub transfer_id: TransferId,
    /// Echoed back so the caller can correlate.
    pub session_id: SessionId,
    /// Optional agent the session was bound to at the time of the upload.
    pub agent_id: Option<AgentId>,
    /// Resolved local path returned by the SFTP adapter (after tilde / home
    /// expansion).
    pub local_path: String,
    /// Remote destination path (echoed unchanged).
    pub remote_path: String,
    /// Total bytes the local file holds at start time. Snapshot value;
    /// progress events deliver the moving counter via the `transfer://`
    /// MCP resource.
    pub total_bytes: u64,
    /// ADR 0010 — byte offset the transfer resumed from. `0` for fresh
    /// uploads. Equal to `total_bytes` when the resume preflight
    /// short-circuited via the Skip plan (destination already matched).
    pub resumed_from: u64,
    /// RFC 3339 timestamp of when the use case spawned the streaming task.
    pub started_at: String,
}
