//! Outbound DTO for `sub_replay`.

use crate::domain::subscription::SubId;

/// Outbound DTO for `sub_replay`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayOutcome {
    /// Affected lane id.
    pub sub_id: SubId,
    /// Cursor the replay was anchored at.
    pub from_cursor: u64,
}
