//! Arguments for the `sub_stats_all` MCP tool. Currently empty — no arguments.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Arguments for the `sub_stats_all` MCP tool. Currently empty —
/// the tool returns aggregate counters across every lane in scope.
///
/// Carries a `_reserved` field with `#[serde(default, skip)]` so the
/// struct stays non-empty (avoids `clippy::empty_structs_with_brackets`)
/// while remaining wire-compatible with `{}`.
#[derive(Debug, Default, Deserialize, Serialize, JsonSchema)]
pub struct SubStatsAllArgs {
    /// Reserved field — not deserialised, never serialised. Future
    /// revisions may layer optional knobs (e.g. `top_n`) here.
    #[serde(default, skip)]
    #[allow(dead_code, reason = "reserved field for forward-compat")]
    _reserved: (),
}
