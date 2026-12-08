//! Outbound DTO carrying the snapshot and the metadata callers must

use bytes::Bytes;

/// Outbound DTO carrying the snapshot and the metadata callers must
/// echo back through `_meta`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadResourceOutcome {
    /// Shell PTY output buffer slice.
    Shell {
        /// Canonical URI (no `?cursor=`).
        uri: String,
        /// UTF-8 lossy slice of the rolling buffer.
        data: Bytes,
        /// New cursor value the peer should pass on the next read.
        cursor: u64,
        /// Cumulative buffer length at snapshot time.
        buffer_size: u64,
        /// Latest sequence number observed.
        last_seq: u64,
        /// Lifecycle hint string ("open" or "closed").
        status: String,
    },
    /// Async command output (interleaved stdout + stderr, v3-compatible).
    Command {
        /// Canonical URI.
        uri: String,
        /// Stdout bytes.
        stdout: Bytes,
        /// Stderr bytes.
        stderr: Bytes,
        /// Composite cursor over the combined payload.
        cursor: u64,
        /// Combined buffer length at snapshot time.
        buffer_size: u64,
        /// Latest sequence number observed.
        last_seq: u64,
        /// Lifecycle hint string.
        status: String,
    },
    /// Point-in-time SFTP transfer progress snapshot.
    Transfer {
        /// Canonical URI.
        uri: String,
        /// JSON-serialised payload (already rendered for transport).
        json_payload: String,
        /// Latest sequence number observed.
        last_seq: u64,
        /// Lifecycle hint string.
        status: String,
    },
    /// SSH session health snapshot.
    Session {
        /// Canonical URI.
        uri: String,
        /// JSON-serialised payload (already rendered for transport).
        json_payload: String,
        /// Latest sequence number observed.
        last_seq: u64,
        /// Lifecycle hint string ("healthy"/"unhealthy"/"unknown").
        status: String,
    },
    /// Port-forwarder event snapshot.
    ///
    /// Always present so the read dispatcher has a single outcome shape.
    /// Only produced when the `port_forward` feature is enabled; the
    /// disabled build rejects `forward://` reads with `FEATURE_DISABLED`
    /// before constructing this variant.
    Forward {
        /// Canonical URI.
        uri: String,
        /// JSON-serialised payload.
        json_payload: String,
        /// Latest sequence number observed.
        last_seq: u64,
        /// Lifecycle hint string.
        status: String,
    },
}
