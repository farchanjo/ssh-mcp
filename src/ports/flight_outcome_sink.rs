//! Publication surface a [`crate::ports::flight_leader::FlightLeader`] drives.

use crate::domain::error::DomainError;
use crate::domain::session::SessionEntity;
use std::fmt;

/// Publication surface a [`crate::ports::flight_leader::FlightLeader`] drives.
///
/// Implemented by the adapter slot. Kept as a trait so this module names
/// no runtime primitive (`Notify`, `OnceCell`) and the layer table keeps
/// `tokio` out of `ports`.
pub trait FlightOutcomeSink: fmt::Debug + Send + Sync {
    /// Publish the leader's session to every follower and release the
    /// identity slot.
    fn succeed(&self, session: &SessionEntity);

    /// Publish the leader's error to every follower and release the
    /// identity slot.
    fn fail(&self, error: &DomainError);
}
