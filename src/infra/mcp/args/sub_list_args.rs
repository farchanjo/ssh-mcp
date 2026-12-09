//! Arguments for the `sub_list` MCP tool.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[expect(
    clippy::unnecessary_wraps,
    reason = "serde requires the fn return type to match the field type Option<T>"
)]
const fn default_summary() -> Option<bool> {
    Some(true)
}

/// Arguments for the `sub_list` MCP tool.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SubListArgs {
    /// Optional URI prefix filter. Returns only subs whose canonical
    /// URI starts with this prefix.
    pub uri_prefix: Option<String>,

    /// Optional peer-id filter. Currently a placeholder — lanes are
    /// not peer-keyed today; reserved for future peer-aware filtering.
    pub peer_id: Option<String>,

    /// Return a bounded count per scheme and state instead of the lane
    /// entries. Default: true. Pass `false` when entry identity or
    /// per-entry fields (`SUB_ID`, uri, `lag_policy`, paused) are needed;
    /// the detail reply is O(N) over lanes while the summary is bounded
    /// by scheme and state.
    #[schemars(default = "default_summary")]
    pub summary: Option<bool>,
}
