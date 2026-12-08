//! Outbound DTO for `sub_close`.

use crate::domain::subscription::SubId;

/// Outbound DTO for `sub_close`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsubscribeOutcome {
    /// Closed lane id.
    pub sub_id: SubId,
    /// URI the lane was bound to (when known — `None` for unknown lanes).
    pub uri: Option<String>,
    /// Lifecycle state observed at close time. Currently always
    /// `closed` after a successful close; reserved for richer
    /// lifecycle integrations.
    pub lifecycle_state: &'static str,
    /// Grace remaining in ms, when the lane was closed before its
    /// grace timer fired. `None` for plain manual closes.
    pub grace_remaining_ms: Option<u32>,
}
