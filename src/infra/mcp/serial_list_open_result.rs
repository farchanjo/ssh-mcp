//! `serial_active` payload.

use crate::infra::mcp::serial_open_entry::SerialOpenEntry;
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::BTreeMap;

/// Grouped counts of a `serial_active` summary. Unlabelled ports group
/// under `(unlabelled)`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SerialActiveCounts {
    /// Open-port count per baud rate, ascending.
    pub by_baud: BTreeMap<u32, usize>,
    /// Open-port count per label.
    pub by_label: BTreeMap<String, usize>,
}

/// `serial_active` payload.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SerialListOpenResult {
    /// Discriminator: always `"serial_active"`.
    pub tool: String,
    /// Always `"ok"`.
    pub status: String,
    /// Open ports; empty on the summary path.
    pub ports: Vec<SerialOpenEntry>,
    /// Total open count.
    pub total: usize,
    /// `true` when the reply is a grouped summary; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<bool>,
    /// Grouped counts over every open port; absent on the detail path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub counts: Option<SerialActiveCounts>,
}
