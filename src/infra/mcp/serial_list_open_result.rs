//! `serial_active` payload.

use crate::infra::mcp::serial_open_entry::SerialOpenEntry;
use schemars::JsonSchema;
use serde::Serialize;
/// `serial_active` payload.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SerialListOpenResult {
    /// Discriminator: always `"serial_active"`.
    pub tool: String,
    /// Always `"ok"`.
    pub status: String,
    /// Open ports.
    pub ports: Vec<SerialOpenEntry>,
    /// Total open count.
    pub total: usize,
}
