//! `serial_close` payload.

use schemars::JsonSchema;
use serde::Serialize;
/// `serial_close` payload.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SerialCloseResult {
    /// Discriminator: always `"serial_close"`.
    pub tool: String,
    /// `"ok"` when a port matched and was closed; `"noop"` when no port
    /// matched the given id.
    pub status: String,
    /// Echoed `SERIAL_ID`.
    pub serial_id: String,
}
