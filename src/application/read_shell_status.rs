//! Lifecycle outcome surfaced to the inbound adapter.

/// Lifecycle outcome surfaced to the inbound adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadShellStatus {
    /// Shell is still open. Returned in snapshot mode and when long-poll
    /// observed `>= min_bytes` new output.
    Open,
    /// Shell transitioned to [`crate::domain::shell_status::ShellStatus::Closed`] before the wait
    /// completed.
    Closed,
    /// Long-poll deadline expired before `min_bytes` new bytes arrived.
    /// `data` carries whatever was buffered at deadline time.
    Timeout,
}
