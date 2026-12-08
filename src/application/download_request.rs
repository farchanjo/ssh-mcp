//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::ids::SessionId;
use crate::domain::lifecycle_policy::LifecyclePolicy;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone)]
pub struct DownloadRequest {
    /// Owning session.
    pub session_id: SessionId,
    /// Remote source path on the SSH server.
    pub remote_path: String,
    /// Local destination path. Tilde expansion / relative-to-home resolution
    /// is the responsibility of the production [`crate::ports::sftp_client::SftpClientPort`] adapter so
    /// the use case stays free of filesystem assumptions.
    pub local_path: String,
    /// v5 Phase 3 — optional lifecycle policy override.
    pub lifecycle_policy: Option<LifecyclePolicy>,
    /// ADR 0010 — opt-in resume from the local tail. Default `false`
    /// preserves v6.0 semantics: every download truncates the destination.
    pub resume: bool,
    /// ADR 0010 — when `resume == true`, hash the resume prefix on both
    /// sides and abort with `RESUME_MISMATCH` on divergence. Default
    /// `false` trusts the prefix verbatim.
    pub verify: bool,
}
