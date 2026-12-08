//! Errors returned by [`crate::application::read_resource::parse_uri`].

use std::error::Error as StdError;
use std::fmt;

/// Errors returned by [`crate::application::read_resource::parse_uri`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// Scheme is not one of the five ssh-mcp schemes.
    BadScheme(String),
    /// The path portion does not contain a non-empty resource id.
    MissingId,
    /// The id segment contains characters outside the safe charset
    /// (`[A-Za-z0-9_-]+`). Rejecting unsafe ids at parse time
    /// prevents downstream URI matching, debouncer-key collisions, and
    /// shell-escaping pitfalls.
    BadIdCharset(String),
    /// The sub-path does not match the scheme (e.g. `shell://abc/progress`).
    BadSubPath {
        /// Expected sub-path.
        expected: &'static str,
        /// Sub-path observed in the URI.
        got: String,
    },
    /// `?cursor=` value is not `auto`, `0`, or a valid `u64`.
    BadCursor(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadScheme(scheme) => write!(
                f,
                "unsupported scheme {scheme:?}: expected one of shell, command, transfer, session, forward, serial"
            ),
            Self::MissingId => write!(f, "resource URI is missing the resource id segment"),
            Self::BadIdCharset(id) => write!(
                f,
                "resource id {id:?} contains unsafe characters: only [A-Za-z0-9_-] allowed"
            ),
            Self::BadSubPath { expected, got } => {
                write!(f, "expected sub-path {expected:?} but found {got:?}")
            }
            Self::BadCursor(value) => write!(
                f,
                "invalid ?cursor= value {value:?}: expected auto, 0, or a non-negative integer"
            ),
        }
    }
}

impl StdError for ParseError {}
