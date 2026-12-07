//! Single-flight guard for `reuse=auto` connects.
//!
//! Concurrent `ssh_connect(reuse=auto)` calls for one
//! [`ConnectIdentity`] must share one SSH handshake. The use case asks the
//! port to [`ConnectFlightPort::begin`] an identity:
//!
//! - [`FlightBegin::Leader`] carries a [`FlightLeader`] guard. The leader
//!   probes, decides and connects, then publishes the persisted
//!   [`SessionEntity`] with [`FlightLeader::succeed`] or the failure with
//!   [`FlightLeader::fail`].
//! - [`FlightBegin::Follower`] carries the leader's already-settled outcome.
//!   A follower never probes and never connects; it renders the leader's
//!   session as a reuse, or returns the leader's error.
//!
//! A leader dropped without publishing releases the identity slot and
//! notifies every follower with [`DomainError::ConnectFailed`] carrying
//! `connect cancelled`, so a cancelled leader can never hang a waiter.
//!
//! The port stays free of `tokio`, `dashmap` and `russh` types: the
//! adapter owns the concrete slot and the wakeup primitive, and the guard
//! only exposes the publication surface.

use std::fmt;
use std::sync::Arc;

use crate::domain::error::DomainError;
use crate::domain::identity::ConnectIdentity;
use crate::domain::session::SessionEntity;

/// Result of joining (or opening) one identity flight.
#[derive(Debug)]
pub enum FlightBegin {
    /// This caller owns the flight and must publish its outcome.
    Leader(FlightLeader),
    /// Another caller owns the flight; this is the leader's settled
    /// outcome. `Err` means the leader failed or was cancelled.
    Follower(Result<SessionEntity, DomainError>),
}

/// Publication surface a [`FlightLeader`] drives.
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

/// Leader guard. Publishes through [`Self::succeed`] / [`Self::fail`];
/// dropping it without a publication publishes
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

    /// Publish a successful session. A no-op once the outcome is set.
    pub fn succeed(&self, session: &SessionEntity) {
        self.sink.succeed(session);
    }

    /// Publish a failed outcome. A no-op once the outcome is set.
    pub fn fail(&self, error: &DomainError) {
        self.sink.fail(error);
    }
}

impl Drop for FlightLeader {
    fn drop(&mut self) {
        self.sink
            .fail(&DomainError::ConnectFailed("connect cancelled".to_string()));
    }
}

/// Single-flight port over identity-keyed connect flights.
#[trait_variant::make(ConnectFlightPort: Send)]
pub trait LocalConnectFlightPort: Sync {
    /// Join the flight for `identity`, or open it when none is in flight.
    ///
    /// A follower future resolves exactly once, with the leader's session
    /// or the leader's error. No follower is left waiting after the leader
    /// publishes or drops.
    async fn begin(&self, identity: ConnectIdentity) -> FlightBegin;
}
