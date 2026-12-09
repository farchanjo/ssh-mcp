//! Outbound DTO surfacing every observable result the rmcp tool wrapper

use crate::domain::command::CommandEntity;

/// Status grouping of a command summary. Closed set: every key renders,
/// zero included, so the block keeps a stable shape.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandCounts {
    /// Commands still executing.
    pub running: usize,
    /// Commands that terminated successfully.
    pub completed: usize,
    /// Commands cancelled by the caller.
    pub cancelled: usize,
    /// Commands that failed.
    pub failed: usize,
}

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
    /// Counts per status over the full filtered set. Present only on the
    /// summary path.
    pub counts: Option<CommandCounts>,
}
