//! Errors raised when constructing an [`crate::domain::address::Address`].

use std::error::Error;
use std::fmt;

/// Errors raised when constructing an [`crate::domain::address::Address`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddressError {
    /// The host string was empty or whitespace-only.
    EmptyHost,
}

impl fmt::Display for AddressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyHost => f.write_str("address host must not be empty"),
        }
    }
}

impl Error for AddressError {}
