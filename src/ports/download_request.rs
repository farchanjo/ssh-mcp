//! Description of an SFTP download request.

use crate::domain::ids::SessionId;

/// Description of a download request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadRequest {
    /// Session that owns the SFTP channel.
    pub session_id: SessionId,
    /// Source path on the remote host.
    pub remote_path: String,
    /// Destination path on the local filesystem.
    pub local_path: String,
    /// Pre-flight the destination size and resume from the first
    /// non-overlapping byte (ADR 0010). Default `false` preserves v6.0
    /// semantics.
    pub resume: bool,
    /// When `resume == true`, hash the resume prefix on both sides
    /// before continuing. Default `false`.
    pub verify: bool,
}
