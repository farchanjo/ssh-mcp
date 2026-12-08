//! Arguments for the `sub_pause` MCP tool.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Arguments for the `sub_pause` MCP tool.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SubPauseArgs {
    /// `SUB_ID` returned from `sub_open` — the lane to pause.
    pub sub_id: String,
}
