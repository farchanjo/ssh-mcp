//! Arguments for the `sub_filter` MCP tool.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Arguments for the `sub_filter` MCP tool.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SubFilterArgs {
    /// `SUB_ID` returned from `sub_open` — the lane whose filter is
    /// being updated.
    pub sub_id: String,

    /// New regex filter. Empty string clears the filter (forward all
    /// events).
    pub regex: String,
}
