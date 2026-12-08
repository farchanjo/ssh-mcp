//! Incremental output frame broadcast by command and shell aggregates.

use crate::domain::events::OutputStream;
use bytes::Bytes;

/// Incremental output frame broadcast by command and shell aggregates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputChunk {
    /// New bytes appended on stdout / stderr.
    Data {
        /// Monotonic per-resource sequence number (starts at 1).
        seq: u64,
        /// Channel that produced the bytes.
        stream: OutputStream,
        /// Bytes appended since the previous frame.
        data: Bytes,
    },
    /// Terminal frame. `exit_code` is `None` when the producer was cancelled,
    /// timed out, or failed before yielding an exit status.
    Closed {
        /// Monotonic per-resource sequence number (starts at 1).
        seq: u64,
        /// Exit code (`None` when missing).
        exit_code: Option<i32>,
    },
}

#[cfg(test)]
mod tests {
    use super::OutputChunk;
    use crate::domain::output_chunk::OutputStream;
    use bytes::Bytes;

    #[test]
    fn output_chunk_data_carries_stream_and_seq() {
        let chunk = OutputChunk::Data {
            seq: 7,
            stream: OutputStream::Stderr,
            data: Bytes::from_static(b"oops"),
        };
        match chunk {
            OutputChunk::Data { seq, stream, data } => {
                assert_eq!(seq, 7);
                assert_eq!(stream, OutputStream::Stderr);
                assert_eq!(data.as_ref(), b"oops");
            }
            OutputChunk::Closed { .. } => unreachable!("wrong variant"),
        }
    }

    #[test]
    fn output_chunk_closed_can_omit_exit_code() {
        let chunk = OutputChunk::Closed {
            seq: 1,
            exit_code: None,
        };
        match chunk {
            OutputChunk::Closed { seq, exit_code } => {
                assert_eq!(seq, 1);
                assert!(exit_code.is_none());
            }
            OutputChunk::Data { .. } => unreachable!("wrong variant"),
        }
    }
}
