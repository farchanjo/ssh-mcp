//! Errors produced by the formatter.

use thiserror::Error;
/// Errors produced by the formatter.
#[derive(Debug, Error)]
pub enum FormatError {
    /// `serde_json` failed to encode the event.
    #[error("event serialisation failed: {0}")]
    Encode(String),
    /// Underlying I/O failure (typically `BrokenPipe` on stdout).
    #[error("stdout write failed: {0}")]
    Io(String),
}
