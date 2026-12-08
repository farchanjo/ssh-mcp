//! `serial_scan` payload — OS-visible serial devices.

use schemars::JsonSchema;
use serde::Serialize;
/// `serial_scan` payload — OS-visible serial devices.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SerialListPortsResult {
    /// Discriminator: always `"serial_scan"`.
    pub tool: String,
    /// Always `"ok"`.
    pub status: String,
    /// Device paths visible to the OS.
    pub paths: Vec<String>,
    /// Total visible count.
    pub total: usize,
}
