//! Marker error returned when `wait_for_drain` exhausts its grace window.

use std::error::Error as StdError;
use std::fmt;
/// Marker error returned when `wait_for_drain` exhausts its grace
/// window. The caller logs a warn-level message and proceeds with
/// task aborts.
#[derive(Debug, Clone, Copy)]
pub struct GraceTimeout;

impl fmt::Display for GraceTimeout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("hard grace timeout elapsed before drain finished")
    }
}

impl StdError for GraceTimeout {}
