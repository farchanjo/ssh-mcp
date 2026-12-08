//! `serial_press` payload.

use schemars::JsonSchema;
use serde::Serialize;
/// `serial_press` payload.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SerialPressResult {
    /// Discriminator: always `"serial_press"`.
    pub tool: String,
    /// Always `"ok"` on the success path.
    pub status: String,
    /// Echoed `SERIAL_ID`.
    pub serial_id: String,
    /// Echoed key label.
    pub key: String,
    /// Echoed repeat count.
    pub repeat: u32,
    /// Bytes enqueued.
    pub bytes_sent: usize,
}
