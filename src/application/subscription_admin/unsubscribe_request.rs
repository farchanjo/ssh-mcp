//! Inbound DTO for `sub_close`.

use crate::domain::subscription::SubId;

/// Inbound DTO for `sub_close`.
#[derive(Debug, Clone)]
pub struct UnsubscribeRequest {
    /// `SubId` to close.
    pub sub_id: SubId,
}
