//! Path to a running SSH agent socket.

use std::fmt;
use std::path::{Path, PathBuf};

/// Path to a running SSH agent socket (e.g. `SSH_AUTH_SOCK`).
///
/// The newtype exists so adapters cannot accidentally accept an
/// arbitrary `PathBuf` and the domain stays free of
/// `tokio::net::UnixStream` references.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AgentSocketPath(PathBuf);

impl AgentSocketPath {
    /// Wrap a raw filesystem path.
    #[must_use]
    pub const fn new(path: PathBuf) -> Self {
        Self(path)
    }

    /// Borrow the underlying path.
    #[must_use]
    pub fn as_path(&self) -> &Path {
        self.0.as_path()
    }

    /// Consume the wrapper and return the owned `PathBuf`.
    #[must_use]
    pub fn into_inner(self) -> PathBuf {
        self.0
    }
}

impl fmt::Display for AgentSocketPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.display())
    }
}

#[cfg(test)]
mod tests {
    use super::AgentSocketPath;
    use std::path::PathBuf;

    #[test]
    fn agent_socket_path_round_trip() {
        let p = AgentSocketPath::new(PathBuf::from("/tmp/agent.sock"));
        assert_eq!(p.as_path().to_string_lossy(), "/tmp/agent.sock");
        assert_eq!(p.to_string(), "/tmp/agent.sock");
    }
}
