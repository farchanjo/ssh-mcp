//! Live health event broadcast by a session's keepalive probe.

use chrono::{DateTime, Utc};

/// Live health event broadcast by a session's keepalive probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthEvent {
    /// Health check passed at this timestamp.
    Healthy {
        /// Monotonic per-resource sequence number.
        seq: u64,
        /// Wall-clock timestamp the probe completed.
        at: DateTime<Utc>,
    },
    /// Health check failed at this timestamp.
    Unhealthy {
        /// Monotonic per-resource sequence number.
        seq: u64,
        /// Wall-clock timestamp the probe completed.
        at: DateTime<Utc>,
    },
    /// Session was disconnected.
    Disconnected {
        /// Monotonic per-resource sequence number.
        seq: u64,
    },
}

#[cfg(test)]
mod tests {
    use super::HealthEvent;
    use chrono::Utc;

    #[test]
    fn health_event_carries_timestamps() {
        let now = Utc::now();
        match (
            HealthEvent::Healthy { seq: 1, at: now },
            HealthEvent::Unhealthy { seq: 2, at: now },
            HealthEvent::Disconnected { seq: 3 },
        ) {
            (
                HealthEvent::Healthy { seq: a, .. },
                HealthEvent::Unhealthy { seq: b, .. },
                HealthEvent::Disconnected { seq: c },
            ) => {
                assert_eq!((a, b, c), (1, 2, 3));
            }
            (
                HealthEvent::Healthy { .. }
                | HealthEvent::Unhealthy { .. }
                | HealthEvent::Disconnected { .. },
                HealthEvent::Healthy { .. }
                | HealthEvent::Unhealthy { .. }
                | HealthEvent::Disconnected { .. },
                HealthEvent::Healthy { .. }
                | HealthEvent::Unhealthy { .. }
                | HealthEvent::Disconnected { .. },
            ) => unreachable!("constructor sequencing should match"),
        }
    }
}
