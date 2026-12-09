//! `serial_scan` payload — OS-visible serial devices.

use schemars::JsonSchema;
use serde::Serialize;
use std::collections::BTreeMap;

/// Device-family grouping of a `serial_scan` summary.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SerialScanCounts {
    /// Count per device family: `ttyUSB`, `ttyACM`, `ttyS`, `cu`, `COM`,
    /// `other`.
    pub by_device: BTreeMap<String, usize>,
}

/// `serial_scan` payload — OS-visible serial devices.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SerialListPortsResult {
    /// Discriminator: always `"serial_scan"`.
    pub tool: String,
    /// Always `"ok"`.
    pub status: String,
    /// Device paths visible to the OS; empty on the summary path.
    pub paths: Vec<String>,
    /// Total visible count.
    pub total: usize,
    /// `true` when the reply is a grouped summary; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<bool>,
    /// Grouped counts over every visible path; absent on the detail path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub counts: Option<SerialScanCounts>,
}
