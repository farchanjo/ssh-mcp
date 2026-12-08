//! Direction of a single SFTP transfer.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Direction of a single SFTP transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferDirection {
    /// Local file is being uploaded to the remote host.
    Upload,
    /// Remote file is being downloaded to the local host.
    Download,
}

impl fmt::Display for TransferDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Upload => f.write_str("upload"),
            Self::Download => f.write_str("download"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TransferDirection;

    #[test]
    fn direction_display() {
        assert_eq!(TransferDirection::Upload.to_string(), "upload");
        assert_eq!(TransferDirection::Download.to_string(), "download");
    }
}
