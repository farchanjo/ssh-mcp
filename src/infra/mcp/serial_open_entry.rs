//! Per-port entry on `serial_active`.

use schemars::JsonSchema;
use serde::Serialize;
/// Per-port entry on `serial_active`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SerialOpenEntry {
    /// `SERIAL_ID`.
    pub serial_id: String,
    /// Device path.
    pub path: String,
    /// Baud rate.
    pub baud_rate: u32,
    /// Optional human label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Subscribe URI.
    pub uri: String,
}
