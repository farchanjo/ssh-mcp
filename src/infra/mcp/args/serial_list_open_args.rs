//! `serial_active` takes no arguments.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// `serial_active` takes no arguments.
#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[allow(
    clippy::empty_structs_with_brackets,
    reason = "schemars derives type:null for unit structs (`pub struct X;`); MCP spec mandates inputSchema.type==object"
)]
pub struct SerialListOpenArgs {}
