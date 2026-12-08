//! Outbound DTO surfacing every observable result the rmcp tool wrapper

use crate::domain::shell_id::ShellId;
use chrono::{DateTime, Utc};

/// Outbound DTO surfacing every observable result the rmcp tool wrapper
/// must render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendKeyOutcome {
    /// Echo of the target shell.
    pub shell_id: ShellId,
    /// Stable label of the encoded key (e.g. `"ctrl_c"`, `"arrow_up"`).
    pub key_label: String,
    /// `+`-joined active modifier label (e.g. `"shift+ctrl"`), `None` when
    /// no modifier was set.
    pub modifier_label: Option<String>,
    /// Echo of the requested repeat factor.
    pub repeat: u8,
    /// Total bytes written to the PTY (`encoded.len() * repeat`).
    pub bytes_sent: usize,
    /// Wall-clock instant at which the use case dispatched the write.
    pub sent_at: DateTime<Utc>,
}
