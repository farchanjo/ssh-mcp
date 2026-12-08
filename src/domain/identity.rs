//! Connection identity shared by the session aggregate and adapters.

use crate::domain::address::Address;

/// Identity pair that keys a single-flight `reuse=auto` connect.
///
/// The pair is the one [`crate::domain::session::SessionEntity::matches_identity`]
/// compares. `agent_id` is deliberately absent: `Auto` reuse already crosses
/// agents and only ranks the matches, so keying on the agent would split one
/// host/user flight into one per agent.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ConnectIdentity {
    address: Address,
    username: String,
}

impl ConnectIdentity {
    /// Build an identity from its endpoint and login user.
    #[must_use]
    pub const fn new(address: Address, username: String) -> Self {
        Self { address, username }
    }

    /// Borrow the SSH endpoint.
    #[must_use]
    pub const fn address(&self) -> &Address {
        &self.address
    }

    /// Borrow the login username.
    #[must_use]
    pub fn username(&self) -> &str {
        &self.username
    }
}

#[cfg(test)]
mod tests {
    use super::ConnectIdentity;
    use crate::domain::address::Address;

    #[test]
    fn connect_identity_equality_uses_address_and_username() {
        let identity = ConnectIdentity::new(
            Address::new("h.example.com".to_string(), 22).expect("address"),
            "alice".to_string(),
        );
        let same = ConnectIdentity::new(
            Address::new("h.example.com".to_string(), 22).expect("address"),
            "alice".to_string(),
        );
        assert_eq!(identity, same);
        assert_eq!(identity.address().port(), 22);
        assert_eq!(identity.username(), "alice");
        let other_port = ConnectIdentity::new(
            Address::new("h.example.com".to_string(), 2222).expect("address"),
            "alice".to_string(),
        );
        assert_ne!(identity, other_port);
        let other_user = ConnectIdentity::new(
            Address::new("h.example.com".to_string(), 22).expect("address"),
            "bob".to_string(),
        );
        assert_ne!(identity, other_user);
    }
}
