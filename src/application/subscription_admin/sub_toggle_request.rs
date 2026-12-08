//! Inbound DTO for `sub_pause` / `sub_resume`.

use crate::domain::subscription::SubId;

/// Inbound DTO for `sub_pause` / `sub_resume`.
#[derive(Debug, Clone)]
pub struct SubToggleRequest {
    /// Lane id to mutate.
    pub sub_id: SubId,
}
