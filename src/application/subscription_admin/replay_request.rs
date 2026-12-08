//! Inbound DTO for `sub_replay`.

use crate::domain::subscription::SubId;

/// Inbound DTO for `sub_replay`.
#[derive(Debug, Clone)]
pub struct ReplayRequest {
    /// Lane id to replay.
    pub sub_id: SubId,
    /// Cursor (byte offset) to replay from.
    pub from_cursor: u64,
}
