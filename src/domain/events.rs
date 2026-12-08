//! Output stream selector fanned out by the runtime ports.
//!
//! Every event carries a monotonic `seq: u64` allocated by the
//! [`crate::ports::subscriber_registry::SubscriberRegistryPort`] so a
//! consumer that recovers from a `Lagged` error can detect gaps.

/// Source channel for an [`crate::domain::output_chunk::OutputChunk`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputStream {
    /// Standard output bytes.
    Stdout,
    /// Standard error bytes.
    Stderr,
}
