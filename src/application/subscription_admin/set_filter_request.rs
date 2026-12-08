//! Inbound DTO for `sub_filter`.

use crate::domain::filter_rule::FilterRule;
use crate::domain::subscription::SubId;

/// Inbound DTO for `sub_filter`.
#[derive(Debug, Clone)]
pub struct SetFilterRequest {
    /// Lane id whose filter is changing.
    pub sub_id: SubId,
    /// New filter rule.
    pub filter: FilterRule,
}
