//! Outbound DTO for `sub_filter`.

use crate::domain::filter_rule::FilterRule;
use crate::domain::subscription::SubId;

/// Outbound DTO for `sub_filter`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetFilterOutcome {
    /// Affected lane id.
    pub sub_id: SubId,
    /// New filter rule.
    pub filter: FilterRule,
}
