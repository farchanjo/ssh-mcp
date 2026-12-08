//! `ssh_transfer_progress` payload.

use schemars::JsonSchema;
use serde::Serialize;
/// `ssh_transfer_progress` payload.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshTransferProgressResult {
    /// Discriminator: always `"ssh_transfer_progress"`.
    pub tool: String,
    /// One of `"running"`, `"completed"`, `"failed"`, `"cancelled"`.
    pub status: String,
    /// Echoed transfer id.
    pub transfer_id: String,
    /// `"upload"` or `"download"`.
    pub direction: String,
    /// Progress in 0..=100.
    pub progress_percent: u8,
    /// Bytes transferred so far.
    pub bytes_transferred: u64,
    /// Total bytes the transfer will move.
    pub total_bytes: u64,
    /// Optional terminal failure description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Successor tool calls advertised to the LLM (only set while
    /// `status = "running"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<Vec<String>>,
}
