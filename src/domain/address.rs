//! SSH endpoint address.

use crate::domain::address_error::AddressError;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Default SSH port (RFC 4253).
pub const DEFAULT_SSH_PORT: u16 = 22;

/// SSH endpoint address.
///
/// The host is a free-form string accepting IPv4, IPv6 (without brackets),
/// or a DNS name. Validation lives in the adapter that opens the socket;
/// the domain only enforces non-empty.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Address {
    host: String,
    port: u16,
}

impl Address {
    /// Build an [`Address`] from host and port.
    ///
    /// # Errors
    ///
    /// Returns `Err` when `host` is empty.
    pub fn new(host: String, port: u16) -> Result<Self, AddressError> {
        if host.trim().is_empty() {
            return Err(AddressError::EmptyHost);
        }
        Ok(Self { host, port })
    }

    /// Build an [`Address`] using the default SSH port.
    ///
    /// # Errors
    ///
    /// Returns `Err` when `host` is empty.
    pub fn with_default_port(host: String) -> Result<Self, AddressError> {
        Self::new(host, DEFAULT_SSH_PORT)
    }

    /// Borrow the host portion.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// Return the port.
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.host, self.port)
    }
}

#[cfg(test)]
mod tests {
    use super::{Address, DEFAULT_SSH_PORT};
    use crate::domain::address_error::AddressError;

    #[test]
    fn address_round_trip_preserves_fields() {
        let addr = Address::new("example.com".to_string(), 2222).expect("address");
        assert_eq!(addr.host(), "example.com");
        assert_eq!(addr.port(), 2222);
        assert_eq!(addr.to_string(), "example.com:2222");
    }

    #[test]
    fn address_with_default_port_uses_22() {
        let addr = Address::with_default_port("h".to_string()).expect("address");
        assert_eq!(addr.port(), DEFAULT_SSH_PORT);
    }

    #[test]
    fn address_rejects_empty_host() {
        let err = Address::new(String::new(), 22).expect_err("expected empty host error");
        assert_eq!(err, AddressError::EmptyHost);
    }

    #[test]
    fn address_rejects_whitespace_host() {
        let err = Address::new("   ".to_string(), 22).expect_err("expected empty host error");
        assert_eq!(err, AddressError::EmptyHost);
    }
}
