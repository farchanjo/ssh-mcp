//! Arguments for the `sub_list` MCP tool.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Arguments for the `sub_list` MCP tool.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SubListArgs {
    /// Optional URI prefix filter. Returns only subs whose canonical
    /// URI starts with this prefix.
    pub uri_prefix: Option<String>,

    /// Optional peer-id filter. Currently a placeholder — lanes are
    /// not peer-keyed today; reserved for future peer-aware filtering.
    pub peer_id: Option<String>,
}
