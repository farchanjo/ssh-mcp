//! Outbound DTO surfacing every observable result the rmcp tool wrapper

use crate::domain::shell_id::ShellId;

/// Outbound DTO surfacing every observable result the rmcp tool wrapper
/// must render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteShellOutcome {
    /// Echo of the targeted shell id so the inbound adapter can render
    /// the response without retaining the original DTO.
    pub shell_id: ShellId,
    /// Number of bytes the SSH writer task accepted. The russh adapter
    /// reports `bytes.len()` on success; alternative adapters (e.g. an
    /// in-memory test fake) may report fewer when scripted to do so.
    pub bytes_written: usize,
    /// RFC 3339 wall-clock timestamp at which the activity touch was
    /// recorded. Mirrors the v3 `touch_activity` callback that bumps the
    /// shell's inactivity TTL countdown.
    pub last_activity_at: String,
}
