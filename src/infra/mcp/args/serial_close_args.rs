//! `serial_close` arguments.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// `serial_close` arguments.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SerialCloseArgs {
    /// `SERIAL_ID` returned by `serial_open`.
    pub serial_id: String,
}
