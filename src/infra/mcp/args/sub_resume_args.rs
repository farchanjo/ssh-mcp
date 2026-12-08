//! Arguments for the `sub_resume` MCP tool.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Arguments for the `sub_resume` MCP tool.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SubResumeArgs {
    /// `SUB_ID` returned from `sub_open` — the lane to resume.
    pub sub_id: String,
}
