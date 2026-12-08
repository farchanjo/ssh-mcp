//! Description of an SFTP upload request.

use crate::domain::ids::SessionId;

/// Description of an upload request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadRequest {
    /// Session that owns the SFTP channel.
    pub session_id: SessionId,
    /// Source path on the local filesystem.
    pub local_path: String,
    /// Destination path on the remote host.
    pub remote_path: String,
    /// Pre-flight the destination size and resume from the first
    /// non-overlapping byte (ADR 0010). Default `false` preserves v6.0
    /// semantics — every transfer truncates the destination and starts
    /// from byte zero.
    pub resume: bool,
    /// When `resume == true`, hash the resume prefix on both sides
    /// before continuing the transfer. A divergent hash aborts with
    /// `RESUME_MISMATCH`. Default `false` trusts the prefix verbatim.
    pub verify: bool,
}
