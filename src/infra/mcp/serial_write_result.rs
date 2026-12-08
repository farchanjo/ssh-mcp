//! `serial_write` payload.

use schemars::JsonSchema;
use serde::Serialize;
/// `serial_write` payload.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SerialWriteResult {
    /// Discriminator: always `"serial_write"`.
    pub tool: String,
    /// Always `"ok"` on the success path.
    pub status: String,
    /// Echoed `SERIAL_ID`.
    pub serial_id: String,
    /// Bytes enqueued for transmission.
    pub bytes_sent: usize,
}
