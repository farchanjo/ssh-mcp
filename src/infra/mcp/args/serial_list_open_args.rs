//! Arguments for the `serial_active` MCP tool.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[expect(
    clippy::unnecessary_wraps,
    reason = "serde requires the fn return type to match the field type Option<T>"
)]
const fn default_summary() -> Option<bool> {
    Some(true)
}

/// Arguments for the `serial_active` MCP tool.
#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SerialListOpenArgs {
    /// Return a bounded count per baud rate and label instead of the
    /// port entries. Default: true. Pass `false` when entry identity or
    /// per-entry fields (`SERIAL_ID`, path, baud, label, uri) are needed;
    /// the detail reply is O(N) over open ports while the summary is
    /// bounded by the distinct baud rates and labels.
    #[schemars(default = "default_summary")]
    pub summary: Option<bool>,
}
