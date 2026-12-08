//! Inbound DTO for `sub_stats`.

use crate::domain::subscription::SubId;

/// Inbound DTO for `sub_stats`.
#[derive(Debug, Clone)]
pub struct SubStatsRequest {
    /// Lane id to inspect.
    pub sub_id: SubId,
}
