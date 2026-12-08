//! Arguments for the `sub_close` MCP tool.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Arguments for the `sub_close` MCP tool.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SubCloseArgs {
    /// `SUB_ID` returned from `sub_open`.
    pub sub_id: String,
}
