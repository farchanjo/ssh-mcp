//! Leader guard for one identity flight.

use crate::domain::error::DomainError;
use crate::domain::session::SessionEntity;
use crate::ports::flight_outcome_sink::FlightOutcomeSink;
use std::sync::Arc;

/// Leader guard. Publishes through [`Self::publish`]; dropping it
/// without a publication publishes
/// `DomainError::ConnectFailed("connect cancelled")` and releases the slot.
#[derive(Debug)]
pub struct FlightLeader {
    sink: Arc<dyn FlightOutcomeSink>,
}

impl FlightLeader {
    /// Wrap the adapter slot that owns the identity flight.
    #[must_use]
    pub fn new(sink: Arc<dyn FlightOutcomeSink>) -> Self {
        Self { sink }
    }

    /// Publish the leader's outcome: the session to every follower on
    /// success, the error on failure. A no-op once the outcome is set.
    pub fn publish(&self, outcome: Result<&SessionEntity, &DomainError>) {
        match outcome {
            Ok(session) => self.sink.succeed(session),
            Err(error) => self.sink.fail(error),
        }
    }
}

impl Drop for FlightLeader {
    fn drop(&mut self) {
        self.sink
            .fail(&DomainError::ConnectFailed("connect cancelled".to_string()));
    }
}
