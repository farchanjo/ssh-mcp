//! Status of an interactive shell session.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt;
/// Status of an interactive shell session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShellStatus {
    /// Shell is open and accepting input
    Open,
    /// Shell has been closed
    Closed,
}

impl fmt::Display for ShellStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open => write!(f, "open"),
            Self::Closed => write!(f, "closed"),
        }
    }
}
