//! Terminal description used when allocating the PTY.

use serde::{Deserialize, Serialize};

/// Terminal description used when allocating the PTY.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellTerminal {
    /// `TERM` value (e.g. `xterm-256color`).
    pub term_type: String,
    /// PTY width in columns.
    pub cols: u32,
    /// PTY height in rows.
    pub rows: u32,
}

impl ShellTerminal {
    /// Build a terminal description.
    #[must_use]
    pub const fn new(term_type: String, cols: u32, rows: u32) -> Self {
        Self {
            term_type,
            cols,
            rows,
        }
    }
}
