//! Inline-push counters bundle returned by `LaneAdmin::inline_stats`.

/// ADR 0012 phase 5 -- inline-push counters bundle returned by
/// [`crate::ports::lane_admin::LaneAdmin::inline_stats`].
///
/// Surfaces the lane opt-in flag together with the matching atomic
/// counters so `sub_stats` can render the v7.1 inline lines (and
/// keep the structured-content twin in sync) without exposing the
/// underlying `LaneState` to higher layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InlineLaneCounters {
    /// Whether the lane has the inline-push gate flipped on.
    pub inline_push: bool,
    /// Cumulative inline notifications delivered to this lane.
    pub inline_events_sent: u64,
    /// Cumulative raw inline bytes delivered, pre-base64.
    pub inline_bytes_sent: u64,
}
