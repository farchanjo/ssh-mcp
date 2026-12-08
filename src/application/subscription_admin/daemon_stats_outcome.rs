//! Outbound DTO for `sub_stats_all`.

/// Outbound DTO for `sub_stats_all`.
#[derive(Debug, Clone, Default)]
pub struct DaemonStatsOutcome {
    /// Total lanes currently open.
    pub lanes_total: usize,
    /// Sum of `events_sent` across every lane.
    pub events_sent_total: u64,
    /// Sum of `bytes_sent` across every lane.
    pub bytes_sent_total: u64,
    /// Sum of `lagged_drops` across every lane.
    pub lagged_drops_total: u64,
    /// Sum of `lagged_recoveries` across every lane.
    pub lagged_recoveries_total: u64,
    /// Highest queue high-watermark observed across every lane.
    pub queue_high_watermark_max: usize,
}
