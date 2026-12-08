//! Inputs for the `SSH_RSYNC: STARTED` render.

use crate::infra::mcp::render::rsync::RsyncTransportLabel;
/// Inputs for the `SSH_RSYNC: STARTED` render.
#[derive(Debug, Clone)]
pub struct StartedRender<'a> {
    /// Minted rsync session id.
    pub rsync_id: &'a str,
    /// Owning SSH session id.
    pub session_id: &'a str,
    /// Source path (local or remote).
    pub src: &'a str,
    /// Destination path (local or remote).
    pub dst: &'a str,
    /// Transport tier the planner picked.
    pub transport: RsyncTransportLabel,
    /// File count the planner expects to handle (`0` when unknown).
    pub files_planned: u64,
    /// Byte count the planner expects to handle (`0` when unknown).
    pub bytes_planned: u64,
    /// Whether the request asked for `--dry-run`.
    pub dry_run: bool,
    /// Whether the request asked for `--delete`.
    pub delete: bool,
}
