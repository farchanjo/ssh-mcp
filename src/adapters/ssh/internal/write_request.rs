//! Outbound write frame consumed by the dedicated writer task.

use bytes::Bytes;
/// Outbound write frame consumed by the dedicated writer task.
///
/// `Data` carries arbitrary input bytes; `Close` requests a graceful
/// channel close and ends the writer loop.
#[derive(Debug)]
pub enum WriteRequest {
    /// Bytes to forward through `ChannelWriter::write`.
    Data(Bytes),
    /// Graceful close request — the writer task closes the channel and exits.
    Close,
}
