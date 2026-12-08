//! Arguments for the `sub_stats` MCP tool.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Arguments for the `sub_stats` MCP tool.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SubStatsArgs {
    /// `SUB_ID` returned from `sub_open` — the lane to inspect.
    pub sub_id: String,
}
