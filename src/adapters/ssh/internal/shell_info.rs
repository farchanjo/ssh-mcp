//! Metadata for an interactive shell session.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Metadata for an interactive shell session.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ShellInfo {
    /// Unique identifier for this shell
    pub shell_id: String,
    /// Session ID where the shell is running
    pub session_id: String,
    /// Terminal type (e.g., "xterm", "vt100")
    pub term_type: String,
    /// Terminal width in columns
    pub cols: u32,
    /// Terminal height in rows
    pub rows: u32,
    /// When the shell was opened (RFC3339 format)
    pub opened_at: String,
}
