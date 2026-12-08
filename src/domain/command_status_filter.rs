//! Status filter applied by the `list_commands` use case.

use crate::domain::command_status::CommandStatus;
use serde::{Deserialize, Serialize};

/// Filter applied to `list_commands` for the optional `status` predicate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandStatusFilter {
    /// Include commands currently running.
    Running,
    /// Include commands that completed (with any exit code).
    Completed,
    /// Include commands cancelled by the user.
    Cancelled,
    /// Include commands that failed to start.
    Failed,
}

impl CommandStatusFilter {
    /// `true` when this filter accepts a given [`CommandStatus`].
    #[must_use]
    pub const fn matches(self, status: CommandStatus) -> bool {
        match (self, status) {
            (Self::Running, CommandStatus::Running)
            | (Self::Completed, CommandStatus::Completed)
            | (Self::Cancelled, CommandStatus::Cancelled)
            | (Self::Failed, CommandStatus::Failed) => true,
            (
                Self::Running | Self::Completed | Self::Cancelled | Self::Failed,
                CommandStatus::Running
                | CommandStatus::Completed
                | CommandStatus::Cancelled
                | CommandStatus::Failed,
            ) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CommandStatusFilter;
    use crate::domain::command_status::CommandStatus;

    #[test]
    fn command_status_filter_matches_only_same_variant() {
        for filter in [
            CommandStatusFilter::Running,
            CommandStatusFilter::Completed,
            CommandStatusFilter::Cancelled,
            CommandStatusFilter::Failed,
        ] {
            for status in [
                CommandStatus::Running,
                CommandStatus::Completed,
                CommandStatus::Cancelled,
                CommandStatus::Failed,
            ] {
                let expected = matches!(
                    (filter, status),
                    (CommandStatusFilter::Running, CommandStatus::Running)
                        | (CommandStatusFilter::Completed, CommandStatus::Completed)
                        | (CommandStatusFilter::Cancelled, CommandStatus::Cancelled)
                        | (CommandStatusFilter::Failed, CommandStatus::Failed)
                );
                assert_eq!(filter.matches(status), expected);
            }
        }
    }
}
