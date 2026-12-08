//! Outbound DTO surfacing every observable result the rmcp tool wrapper

use crate::domain::agent_id::AgentId;
use crate::domain::ids::SessionId;
use crate::domain::transfer_id::TransferId;

/// Outbound DTO surfacing every observable result the rmcp tool wrapper
/// must render.
///
/// Mirrors the shape of
/// [`crate::application::upload_outcome::UploadOutcome`] so the inbound
/// adapter can render both directions through a single helper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadOutcome {
    /// Freshly minted transfer id.
    pub transfer_id: TransferId,
    /// Echoed back so the caller can correlate.
    pub session_id: SessionId,
    /// Optional agent the session was bound to at the time of the download.
    pub agent_id: Option<AgentId>,
    /// Resolved local path returned by the SFTP adapter (after tilde / home
    /// expansion).
    pub local_path: String,
    /// Remote source path (echoed unchanged).
    pub remote_path: String,
    /// Total bytes the remote file holds at start time. `0` when the
    /// adapter could not resolve the metadata before spawning the task —
    /// progress events on `transfer://<id>/progress` deliver the
    /// authoritative running counter.
    pub total_bytes: u64,
    /// ADR 0010 — byte offset the transfer resumed from. `0` for fresh
    /// downloads.
    pub resumed_from: u64,
    /// RFC 3339 timestamp of when the use case spawned the streaming task.
    pub started_at: String,
}
