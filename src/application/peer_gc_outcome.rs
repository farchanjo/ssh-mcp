//! Outbound DTO carrying the scan tally.

/// Outbound DTO carrying the scan tally.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PeerGcOutcome {
    /// Number of peers whose transport had closed and were dropped.
    pub peers_dropped: usize,
}
