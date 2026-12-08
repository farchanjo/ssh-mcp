//! Description of a command to execute on an established session.

use crate::domain::ids::SessionId;
use std::time::Duration;

/// Description of a command to execute on an established session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandRequest {
    /// Session that hosts the channel.
    pub session_id: SessionId,
    /// Verbatim shell command line.
    pub command: String,
    /// Optional timeout overriding the per-session default.
    pub timeout: Option<Duration>,
    /// Whether the channel must allocate a PTY.
    pub pty: bool,
}

impl CommandRequest {
    /// Build a non-PTY command request with the per-session default timeout.
    #[must_use]
    pub const fn new(session_id: SessionId, command: String) -> Self {
        Self {
            session_id,
            command,
            timeout: None,
            pty: false,
        }
    }

    /// Override the timeout.
    #[must_use]
    pub const fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Force PTY allocation.
    #[must_use]
    pub const fn with_pty(mut self, pty: bool) -> Self {
        self.pty = pty;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::CommandRequest;
    use crate::domain::ids::SessionId;
    use std::time::Duration;

    #[test]
    fn command_request_builder_sets_timeout_and_pty() {
        let req = CommandRequest::new(SessionId::new("s".to_string()), "ls".to_string())
            .with_timeout(Duration::from_secs(5))
            .with_pty(true);
        assert_eq!(req.command, "ls");
        assert_eq!(req.timeout, Some(Duration::from_secs(5)));
        assert!(req.pty);
    }
}
