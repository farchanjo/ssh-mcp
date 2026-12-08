//! Domain-level authentication failures surfaced by the
//! [`crate::ports::auth_strategy::AuthStrategyPort`] chain.

/// Domain-level authentication failures.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AuthError {
    /// Provided credentials were rejected by the server.
    #[error("authentication rejected by server")]
    Rejected,
    /// No strategy in the chain succeeded for the supplied credentials.
    #[error("no authentication strategy succeeded")]
    Exhausted,
    /// Required credential material was missing or malformed.
    #[error("invalid credential payload: {0}")]
    InvalidCredential(String),
    /// SSH agent socket could not be reached.
    #[error("agent unavailable: {0}")]
    AgentUnavailable(String),
    /// Underlying transport / handshake error reported by the adapter.
    #[error("authentication transport error: {0}")]
    Transport(String),
}

#[cfg(test)]
mod tests {
    use super::AuthError;

    #[test]
    fn auth_error_messages_are_descriptive() {
        assert_eq!(
            AuthError::Rejected.to_string(),
            "authentication rejected by server"
        );
        assert_eq!(
            AuthError::Exhausted.to_string(),
            "no authentication strategy succeeded"
        );
        assert_eq!(
            AuthError::InvalidCredential("missing pem".to_string()).to_string(),
            "invalid credential payload: missing pem"
        );
        assert_eq!(
            AuthError::AgentUnavailable("ENOENT".to_string()).to_string(),
            "agent unavailable: ENOENT"
        );
        assert_eq!(
            AuthError::Transport("eof".to_string()).to_string(),
            "authentication transport error: eof"
        );
    }
}
