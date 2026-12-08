//! Live event broadcast by an active port-forwarder.

use chrono::{DateTime, Utc};

/// Live event broadcast by an active port-forwarder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForwardEvent {
    /// Local connection accepted from the given remote address.
    Accept {
        /// Monotonic per-resource sequence number.
        seq: u64,
        /// Remote peer address as a printable string (`IP:port`).
        client_addr: String,
        /// Wall-clock timestamp.
        at: DateTime<Utc>,
    },
    /// Forwarded connection closed; aggregated byte counts are reported.
    Close {
        /// Monotonic per-resource sequence number.
        seq: u64,
        /// Remote peer address as a printable string.
        client_addr: String,
        /// Bytes received from the local client.
        bytes_in: u64,
        /// Bytes sent to the local client.
        bytes_out: u64,
        /// Wall-clock timestamp.
        at: DateTime<Utc>,
    },
    /// Forwarder task shut down — no further events will be emitted.
    Stopped {
        /// Monotonic per-resource sequence number.
        seq: u64,
    },
}

#[cfg(test)]
mod tests {
    use super::ForwardEvent;
    use chrono::Utc;

    #[test]
    fn forward_event_close_carries_byte_counts() {
        let now = Utc::now();
        let evt = ForwardEvent::Close {
            seq: 42,
            client_addr: "10.0.0.1:1024".to_string(),
            bytes_in: 100,
            bytes_out: 200,
            at: now,
        };
        match evt {
            ForwardEvent::Close {
                seq,
                client_addr,
                bytes_in,
                bytes_out,
                at,
            } => {
                assert_eq!(seq, 42);
                assert_eq!(client_addr, "10.0.0.1:1024");
                assert_eq!(bytes_in, 100);
                assert_eq!(bytes_out, 200);
                assert_eq!(at, now);
            }
            ForwardEvent::Accept { .. } | ForwardEvent::Stopped { .. } => {
                unreachable!("wrong variant")
            }
        }
    }
}
