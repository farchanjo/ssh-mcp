//! Paired aggregate counters of the channel mux.
//!
//! The event and byte totals are written together after each successful
//! drain and read together by `aggregate_stats`; they stay `Relaxed`
//! because they are sampled observability values, never synchronisation
//! primitives.

use std::sync::atomic::{AtomicU64, Ordering};

/// Sampled event and byte totals of the mux.
#[derive(Debug, Default)]
pub(super) struct MuxCounters {
    /// Events forwarded to the outbound sink.
    events_sent: AtomicU64,
    /// Payload bytes forwarded to the outbound sink.
    bytes_sent: AtomicU64,
}

impl MuxCounters {
    /// Record one forwarded event and its payload size.
    pub(super) fn record(&self, payload_size: usize) {
        self.events_sent.fetch_add(1, Ordering::Relaxed);
        let bytes = u64::try_from(payload_size).unwrap_or(u64::MAX);
        self.bytes_sent.fetch_add(bytes, Ordering::Relaxed);
    }

    /// Snapshot `(events_sent, bytes_sent)`.
    pub(super) fn snapshot(&self) -> (u64, u64) {
        (
            self.events_sent.load(Ordering::Relaxed),
            self.bytes_sent.load(Ordering::Relaxed),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::MuxCounters;

    #[test]
    fn record_accumulates_both_counters() {
        let counters = MuxCounters::default();
        counters.record(16);
        counters.record(4);
        assert_eq!(counters.snapshot(), (2, 20));
    }

    #[test]
    fn fresh_counters_are_zero() {
        assert_eq!(MuxCounters::default().snapshot(), (0, 0));
    }
}
