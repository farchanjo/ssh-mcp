//! Single-flight port for `reuse=auto` connects.
//!
//! Concurrent `ssh_connect(reuse=auto)` calls for one
//! [`ConnectIdentity`] must share one SSH handshake. The use case asks the
//! port to [`LocalConnectFlightPort::begin`] an identity:
//!
//! - [`crate::ports::flight_begin::FlightBegin::Leader`] carries a
//!   [`crate::ports::flight_leader::FlightLeader`] guard. The leader
//!   probes, decides and connects, then publishes the persisted
//!   [`crate::domain::session::SessionEntity`] or the failure with
//!   [`crate::ports::flight_leader::FlightLeader::publish`].
//! - [`crate::ports::flight_begin::FlightBegin::Follower`] carries the
//!   leader's already-settled outcome. A follower never probes and never
//!   connects; it renders the leader's session as a reuse, or returns the
//!   leader's error.
//!
//! A leader dropped without publishing releases the identity slot and
//! notifies every follower with [`crate::domain::error::DomainError::ConnectFailed`] carrying
//! `connect cancelled`, so a cancelled leader can never hang a waiter.
//!
//! The port stays free of `tokio`, `dashmap` and `russh` types: the
//! adapter owns the concrete slot and the wakeup primitive, and the guard
//! only exposes the publication surface.

use crate::domain::identity::ConnectIdentity;
use crate::ports::flight_begin::FlightBegin;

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
