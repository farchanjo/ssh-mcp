//! `serial_write` arguments. The payload accepts plain UTF-8 text or base64-encoded bytes; exactly one.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// `serial_write` arguments. The payload accepts plain UTF-8
/// text (`text` field) OR base64-encoded raw bytes (`bytes_base64`)
/// for binary protocols. Exactly one must be supplied.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SerialWriteArgs {
    /// `SERIAL_ID` returned by `serial_open`.
    pub serial_id: String,
    /// UTF-8 text payload. Newlines are NOT auto-appended; pass `"foo\n"`
    /// or use `serial_press` for `enter` / `cr` / `lf`.
    #[serde(default)]
    pub text: Option<String>,
    /// Base64-encoded raw bytes (binary protocols, packed frames).
    #[serde(default)]
    pub bytes_base64: Option<String>,
}
