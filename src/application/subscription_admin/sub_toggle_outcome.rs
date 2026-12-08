//! Outbound DTO for pause/resume.

use crate::domain::subscription::SubId;

/// Outbound DTO for pause/resume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubToggleOutcome {
    /// Affected lane id.
    pub sub_id: SubId,
    /// New paused flag.
    pub paused: bool,
}
