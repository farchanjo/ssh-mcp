//! Arguments for the `ssh_rsync_stats` MCP tool.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Arguments for the `ssh_rsync_stats` MCP tool.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SshRsyncStatsArgs {
    /// `RSYNC_ID` returned from `ssh_rsync`.
    pub rsync_id: String,
}
