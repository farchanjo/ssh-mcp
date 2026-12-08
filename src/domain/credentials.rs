//! Authentication material requested by a use case.

use crate::domain::agent_socket_path::AgentSocketPath;

/// Authentication material requested by a use case. Concrete handshakes are
/// performed by [`crate::ports::auth_strategy::AuthStrategyPort`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Credentials {
    /// Username + password pair.
    Password {
        /// Login name.
        username: String,
        /// Plaintext password (kept off `Display` representations).
        password: String,
    },
    /// Username + private key, optionally encrypted.
    PrivateKey {
        /// Login name.
        username: String,
        /// PEM-encoded private key material.
        key_pem: String,
        /// Optional passphrase that decrypts the key.
        passphrase: Option<String>,
    },
    /// Username delegated to a running SSH agent at the given socket path.
    Agent {
        /// Login name.
        username: String,
        /// Optional explicit agent socket path. `None` means the adapter
        /// reads `SSH_AUTH_SOCK` itself.
        socket: Option<AgentSocketPath>,
    },
}

impl Credentials {
    /// Borrow the username regardless of the underlying authentication
    /// method.
    #[must_use]
    pub fn username(&self) -> &str {
        match self {
            Self::Password { username, .. }
            | Self::PrivateKey { username, .. }
            | Self::Agent { username, .. } => username,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Credentials;

    #[test]
    fn credentials_username_accessor_covers_all_variants() {
        let pwd = Credentials::Password {
            username: "alice".to_string(),
            password: "x".to_string(),
        };
        let pk = Credentials::PrivateKey {
            username: "bob".to_string(),
            key_pem: "...".to_string(),
            passphrase: None,
        };
        let agent = Credentials::Agent {
            username: "carol".to_string(),
            socket: None,
        };
        assert_eq!(pwd.username(), "alice");
        assert_eq!(pk.username(), "bob");
        assert_eq!(agent.username(), "carol");
    }
}
