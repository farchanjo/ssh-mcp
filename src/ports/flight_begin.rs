//! Result of joining (or opening) one identity flight.

use crate::domain::error::DomainError;
use crate::domain::session::SessionEntity;
use crate::ports::flight_leader::FlightLeader;

/// Result of joining (or opening) one identity flight.
#[derive(Debug)]
pub enum FlightBegin {
    /// This caller owns the flight and must publish its outcome.
    Leader(FlightLeader),
    /// Another caller owns the flight; this is the leader's settled
    /// outcome. `Err` means the leader failed or was cancelled.
    Follower(Result<SessionEntity, DomainError>),
}
