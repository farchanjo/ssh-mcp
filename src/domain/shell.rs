//! Interactive shell aggregate value object.
//!
//! Mirrors the v3 `crate::adapters::ssh::internal::shell_info::ShellInfo` payload
//! without any tokio coupling.

use crate::domain::ids::SessionId;
use crate::domain::shell_id::ShellId;
use crate::domain::shell_status::ShellStatus;
use crate::domain::shell_terminal::ShellTerminal;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Snapshot of a single interactive shell session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellEntity {
    /// Stable identifier.
    pub id: ShellId,
    /// Owning session.
    pub session_id: SessionId,
    /// Terminal description.
    pub terminal: ShellTerminal,
    /// Wall-clock timestamp the shell was opened.
    pub opened_at: DateTime<Utc>,
    /// Lifecycle state.
    pub status: ShellStatus,
    /// Auto-close TTL applied when no read or write occurs.
    pub inactivity_ttl: Duration,
    /// Maximum number of bytes retained in the rolling output buffer.
    pub max_buffer_size: u64,
}

impl ShellEntity {
    /// Build a fresh shell snapshot in [`ShellStatus::Open`].
    #[must_use]
    pub const fn new(
        id: ShellId,
        session_id: SessionId,
        terminal: ShellTerminal,
        opened_at: DateTime<Utc>,
        inactivity_ttl: Duration,
        max_buffer_size: u64,
    ) -> Self {
        Self {
            id,
            session_id,
            terminal,
            opened_at,
            status: ShellStatus::Open,
            inactivity_ttl,
            max_buffer_size,
        }
    }

    /// Flip the lifecycle to [`ShellStatus::Closed`].
    #[must_use]
    pub const fn close(mut self) -> Self {
        self.status = ShellStatus::Closed;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::ShellEntity;
    use crate::domain::ids::SessionId;
    use crate::domain::shell_id::ShellId;
    use crate::domain::shell_status::ShellStatus;
    use crate::domain::shell_terminal::ShellTerminal;
    use chrono::Utc;
    use std::time::Duration;

    #[test]
    fn shell_entity_close_flips_status() {
        let entity = ShellEntity::new(
            ShellId::new("sh-1".to_string()),
            SessionId::new("s-1".to_string()),
            ShellTerminal::new("xterm".to_string(), 80, 24),
            Utc::now(),
            Duration::from_secs(600),
            10 * 1024 * 1024,
        );
        assert_eq!(entity.status, ShellStatus::Open);
        let closed = entity.close();
        assert_eq!(closed.status, ShellStatus::Closed);
    }
}
