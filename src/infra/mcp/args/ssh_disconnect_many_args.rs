//! Arguments for the `ssh_disconnect_many` MCP tool — best-effort bulk disconnect.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Arguments for the `ssh_disconnect_many` MCP tool — best-effort
/// bulk disconnect of multiple sessions in a single call.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SshDisconnectManyArgs {
    /// 1..=64 `SESSION_ID`s to disconnect. Per-id failures are
    /// reported in the response and do not abort the remaining
    /// disconnects.
    pub session_ids: Vec<String>,
}
