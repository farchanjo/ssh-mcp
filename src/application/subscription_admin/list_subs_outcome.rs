//! Outbound DTO for `sub_list`.

use crate::ports::sub_summary::SubSummary;

/// Outbound DTO for `sub_list`.
#[derive(Debug, Clone)]
pub struct ListSubsOutcome {
    /// Filtered lane summaries.
    pub subs: Vec<SubSummary>,
}
