//! Outbound DTO surfacing every observable result the rmcp tool wrapper

use crate::domain::command::CommandEntity;

/// Outbound DTO surfacing every observable result the rmcp tool wrapper
/// must render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListCommandsOutcome {
    /// Commands matching the filters, sorted by `started_at` ascending and
    /// truncated to the resolved `max_items` cap.
    pub commands: Vec<CommandEntity>,
    /// Total matches **before** the `max_items` truncation. Allows the
    /// caller to render a "showing N of M" hint without losing the
    /// unbounded figure.
    pub total: usize,
}
