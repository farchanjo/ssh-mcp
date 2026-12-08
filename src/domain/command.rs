//! Async command aggregate value object.
//!
//! `CommandEntity` is the snapshot the use case publishes back to callers.

use crate::domain::command_id::CommandId;
use crate::domain::command_status::CommandStatus;
use crate::domain::ids::SessionId;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Snapshot of an async command as published by storage / list endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandEntity {
    /// Stable identifier minted at execute time.
    pub id: CommandId,
    /// Owning session.
    pub session_id: SessionId,
    /// Verbatim shell command line.
    pub command: String,
    /// Lifecycle state.
    pub status: CommandStatus,
    /// Wall-clock timestamp the command was started.
    pub started_at: DateTime<Utc>,
    /// Captured exit code (set when [`CommandEntity::status`] becomes `Completed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// Whether the command exited because the configured timeout fired.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub timed_out: bool,
}

impl CommandEntity {
    /// Build a fresh [`CommandEntity`] in [`CommandStatus::Running`] state.
    #[must_use]
    pub const fn new(
        id: CommandId,
        session_id: SessionId,
        command: String,
        started_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            session_id,
            command,
            status: CommandStatus::Running,
            started_at,
            exit_code: None,
            timed_out: false,
        }
    }

    /// Apply a terminal exit code and flip status to [`CommandStatus::Completed`].
    #[must_use]
    pub const fn complete(mut self, exit_code: i32, timed_out: bool) -> Self {
        self.status = CommandStatus::Completed;
        self.exit_code = Some(exit_code);
        self.timed_out = timed_out;
        self
    }

    /// Flip status to [`CommandStatus::Cancelled`].
    #[must_use]
    pub const fn cancel(mut self) -> Self {
        self.status = CommandStatus::Cancelled;
        self
    }

    /// Flip status to [`CommandStatus::Failed`].
    #[must_use]
    pub const fn fail(mut self) -> Self {
        self.status = CommandStatus::Failed;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::CommandEntity;
    use crate::domain::command_id::CommandId;
    use crate::domain::command_status::CommandStatus;
    use crate::domain::ids::SessionId;
    use chrono::Utc;

    #[test]
    fn command_entity_lifecycle_transitions() {
        let entity = CommandEntity::new(
            CommandId::new("c".to_string()),
            SessionId::new("s".to_string()),
            "echo".to_string(),
            Utc::now(),
        );
        assert_eq!(entity.status, CommandStatus::Running);
        let done = entity.clone().complete(0, false);
        assert_eq!(done.status, CommandStatus::Completed);
        assert_eq!(done.exit_code, Some(0));
        assert!(!done.timed_out);

        let cancelled = entity.clone().cancel();
        assert_eq!(cancelled.status, CommandStatus::Cancelled);

        let failed = entity.fail();
        assert_eq!(failed.status, CommandStatus::Failed);
    }
}
