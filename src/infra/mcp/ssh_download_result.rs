//! `ssh_download` payload — SFTP download `STARTED` snapshot.

use schemars::JsonSchema;
use serde::Serialize;
/// `ssh_download` payload — SFTP download `STARTED` snapshot.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshDownloadResult {
    /// Discriminator: always `"ssh_download"`.
    pub tool: String,
    /// Lifecycle status; `"started"` for the async transfer path.
    pub status: String,
    /// Newly-minted transfer id.
    pub transfer_id: String,
    /// Owning session.
    pub session_id: String,
    /// Inherited grouping id, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// Source path (remote for download).
    pub from: String,
    /// Destination path (local for download).
    pub to: String,
    /// Total payload size in bytes.
    pub size_bytes: u64,
    /// Successor tool calls advertised to the LLM.
    pub next: Vec<String>,
}
