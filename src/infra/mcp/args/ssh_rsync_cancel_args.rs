//! Arguments for the `ssh_rsync_cancel` MCP tool.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Arguments for the `ssh_rsync_cancel` MCP tool.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SshRsyncCancelArgs {
    /// `RSYNC_ID` returned from `ssh_rsync`.
    pub rsync_id: String,
}
