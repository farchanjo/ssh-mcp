//! Failure modes for [`crate::adapters::serial::state::write_port`].

use crate::domain::serial_id::SerialId;
use thiserror::Error;
/// Failure modes for [`crate::adapters::serial::state::write_port`].
#[derive(Debug, Error)]
pub enum SerialWriteError {
    /// No open port matches the given `SerialId`.
    #[error("serial port not found: {0}")]
    NotFound(SerialId),
    /// Write queue is full — the consumer is slower than the producer.
    /// Equivalent to TCP backpressure on a stalled writer; callers
    /// should retry after a short local sleep or pause production.
    #[error("write queue full for {0}")]
    Backpressure(SerialId),
}
