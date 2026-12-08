//! Internal data types used by the SSH adapter (legacy leftover,
//! relocated in H17.6 P1 from the former v3 types module to
//! `crate::adapters::ssh::internal::types`).
//!
//! Response types that used to be returned directly by MCP tools were
//! removed in v2.0. The types that remain here are pure internal data
//! carriers used by the SSH adapter's runtime state (commands + shells),
//! plus a one-shot `SshCommandResponse` used by the health-check path that
//! executes `echo 1` on idle sessions.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Internal representation of a command's one-shot result (used by the
/// health-check path that executes `echo 1` on idle sessions).
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub(crate) struct SshCommandResponse {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    /// Whether the command timed out (partial output may be available)
    #[serde(default)]
    pub timed_out: bool,
}

#[cfg(test)]
mod tests {

    mod async_command_status {
        use crate::adapters::ssh::internal::async_command_status::AsyncCommandStatus;

        #[test]
        fn display_trait() {
            assert_eq!(format!("{}", AsyncCommandStatus::Running), "running");
            assert_eq!(format!("{}", AsyncCommandStatus::Completed), "completed");
            assert_eq!(format!("{}", AsyncCommandStatus::Cancelled), "cancelled");
            assert_eq!(format!("{}", AsyncCommandStatus::Failed), "failed");
        }

        #[test]
        fn copy_and_equality() {
            let a = AsyncCommandStatus::Running;
            let b = a;
            assert_eq!(a, b);
            assert_ne!(AsyncCommandStatus::Running, AsyncCommandStatus::Completed);
        }
    }

    mod shell_status {
        use crate::adapters::ssh::internal::shell_status::ShellStatus;

        #[test]
        fn display_trait() {
            assert_eq!(format!("{}", ShellStatus::Open), "open");
            assert_eq!(format!("{}", ShellStatus::Closed), "closed");
        }
    }

    mod async_command_info {
        use crate::adapters::ssh::internal::async_command_info::AsyncCommandInfo;
        use crate::adapters::ssh::internal::async_command_status::AsyncCommandStatus;

        #[test]
        fn clone_preserves_fields() {
            let info = AsyncCommandInfo {
                command_id: "c".to_string(),
                session_id: "s".to_string(),
                command: "ls".to_string(),
                status: AsyncCommandStatus::Running,
                started_at: "t".to_string(),
            };
            let cloned = info.clone();
            assert_eq!(cloned.command_id, "c");
            assert_eq!(cloned.status, AsyncCommandStatus::Running);
        }
    }

    mod shell_info {
        use crate::adapters::ssh::internal::shell_info::ShellInfo;

        #[test]
        fn clone_preserves_fields() {
            let info = ShellInfo {
                shell_id: "sh".to_string(),
                session_id: "s".to_string(),
                term_type: "xterm".to_string(),
                cols: 80,
                rows: 24,
                opened_at: "t".to_string(),
            };
            let cloned = info.clone();
            assert_eq!(cloned.shell_id, "sh");
            assert_eq!(cloned.term_type, "xterm");
        }
    }
}
