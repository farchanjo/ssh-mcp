//! Lifecycle states of a transfer.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Lifecycle states of a transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferStatus {
    /// Transfer is currently in progress.
    Running,
    /// Transfer finished successfully.
    Completed,
    /// Transfer failed before completion.
    Failed,
    /// Transfer was cancelled by the operator.
    Cancelled,
}

impl fmt::Display for TransferStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Running => f.write_str("running"),
            Self::Completed => f.write_str("completed"),
            Self::Failed => f.write_str("failed"),
            Self::Cancelled => f.write_str("cancelled"),
        }
    }
}
