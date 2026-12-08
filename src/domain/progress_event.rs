//! Live progress event broadcast by an SFTP transfer.

/// Live progress event broadcast by an SFTP transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressEvent {
    /// Transfer made progress — `bytes_transferred` was just updated.
    Tick {
        /// Monotonic per-resource sequence number (starts at 1).
        seq: u64,
        /// Cumulative bytes transferred so far.
        bytes_transferred: u64,
        /// Total bytes to transfer.
        total_bytes: u64,
    },
    /// Transfer terminated successfully.
    Completed {
        /// Monotonic per-resource sequence number.
        seq: u64,
        /// Final cumulative byte count.
        bytes_transferred: u64,
    },
    /// Transfer failed (failure description lives on the transfer entity).
    Failed {
        /// Monotonic per-resource sequence number.
        seq: u64,
    },
    /// Transfer was cancelled.
    Cancelled {
        /// Monotonic per-resource sequence number.
        seq: u64,
    },
}

#[cfg(test)]
mod tests {
    use super::ProgressEvent;

    #[test]
    fn progress_event_variants_round_trip_via_match() {
        for evt in [
            ProgressEvent::Tick {
                seq: 1,
                bytes_transferred: 32,
                total_bytes: 1024,
            },
            ProgressEvent::Completed {
                seq: 2,
                bytes_transferred: 1024,
            },
            ProgressEvent::Failed { seq: 3 },
            ProgressEvent::Cancelled { seq: 4 },
        ] {
            // exhaustive match — must cover every variant explicitly.
            match evt {
                ProgressEvent::Tick { seq, .. }
                | ProgressEvent::Completed { seq, .. }
                | ProgressEvent::Failed { seq }
                | ProgressEvent::Cancelled { seq } => {
                    assert!(seq >= 1);
                }
            }
        }
    }
}
