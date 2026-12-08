//! `serial_open` payload.

use schemars::JsonSchema;
use serde::Serialize;
/// `serial_open` payload.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SerialOpenResult {
    /// Discriminator: always `"serial_open"`.
    pub tool: String,
    /// Always `"ok"` on the success path.
    pub status: String,
    /// `SERIAL_ID` minted for this open port. Pass to
    /// `serial_close`, `serial_write`, `serial_press`.
    pub serial_id: String,
    /// Echoed device path.
    pub path: String,
    /// Echoed baud rate.
    pub baud_rate: u32,
    /// Resolved data bits.
    pub data_bits: u8,
    /// Resolved stop bits (`"1"` / `"2"`).
    pub stop_bits: String,
    /// Resolved parity (`"none"` / `"odd"` / `"even"`).
    pub parity: String,
    /// Resolved flow control (`"none"` / `"software"` / `"hardware"`).
    pub flow_control: String,
    /// Subscribe URI.
    pub uri: String,
}
