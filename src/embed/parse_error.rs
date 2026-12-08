//! Errors produced when decoding a single NDJSON line.

use thiserror::Error;
/// Errors produced when decoding a single NDJSON line.
#[derive(Debug, Error)]
pub enum ParseError {
    /// The line exceeded the configured `SSH_NDJSON_LINE_MAX` cap.
    #[error("NDJSON line exceeds configured max ({0} bytes)")]
    LineTooLong(usize),
    /// The line was not valid UTF-8.
    #[error("NDJSON line is not valid UTF-8: {0}")]
    InvalidUtf8(String),
    /// `serde_json` failed to decode the line into an [`crate::embed::parser::Op`].
    #[error("invalid NDJSON op: {0}")]
    InvalidJson(String),
    /// Underlying I/O failure.
    #[error("I/O error reading NDJSON: {0}")]
    Io(String),
}
