//! Outcome of reading the next NDJSON line from stdin. A single malformed line yields `Invalid`; EOF yields `Eof`.

use crate::embed::parse_error::ParseError;
use crate::embed::parser::Op;
/// Outcome of reading the next NDJSON line from stdin. A single
/// malformed line produces [`ParseOutcome::Invalid`] (the daemon
/// continues); EOF / I/O closure produces [`ParseOutcome::Eof`].
#[derive(Debug)]
pub enum ParseOutcome {
    /// Successfully decoded one op.
    Op(Op),
    /// Decoding failed but the reader is still alive.
    Invalid(ParseError),
    /// Stdin has reached EOF.
    Eof,
}
