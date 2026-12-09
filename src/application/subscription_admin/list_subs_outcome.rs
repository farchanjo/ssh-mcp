//! Outbound DTO for `sub_list`.

use crate::ports::sub_summary::SubSummary;

/// Scheme grouping of a subscription summary. Closed set: every key
/// renders, zero included, so the block keeps a stable shape.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SchemeCounts {
    /// Lanes over `shell://`.
    pub shell: usize,
    /// Lanes over `command://`.
    pub command: usize,
    /// Lanes over `transfer://`.
    pub transfer: usize,
    /// Lanes over `session://`.
    pub session: usize,
    /// Lanes over `forward://`.
    pub forward: usize,
    /// Lanes over `serial://`.
    pub serial: usize,
    /// Lanes over `rsync://`.
    pub rsync: usize,
}

/// Grouped counts of a subscription summary.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubCounts {
    /// Lane count per resource scheme.
    pub by_scheme: SchemeCounts,
    /// Lanes currently draining.
    pub active: usize,
    /// Lanes currently paused.
    pub paused: usize,
}

/// Outbound DTO for `sub_list`.
#[derive(Debug, Clone)]
pub struct ListSubsOutcome {
    /// Filtered lane summaries; empty on the summary path.
    pub subs: Vec<SubSummary>,
    /// Total filtered lane count **before** the summary cleared the entries.
    pub total: usize,
    /// Grouped counts over the full filtered set. Present only on the
    /// summary path.
    pub counts: Option<SubCounts>,
}
