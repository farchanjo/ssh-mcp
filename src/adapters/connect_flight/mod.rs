//! Single-flight adapter for `reuse=auto` connects.
//!
//! One [`FlightSlot`] per [`ConnectIdentity`] lives in a `DashMap`; a
//! slot carries a `Notify` waker and a write-once outcome cell. The first
//! caller inserts the slot and becomes the leader; every caller that
//! arrives while the leader is in flight waits on the waker and then reads
//! the cell.
//!
//! ## Lock-free contract
//!
//! - No `Mutex` and no `RwLock`: `DashMap`, `Notify` and `OnceCell` only.
//! - No shard guard is held across an `.await`: `begin` drops the entry
//!   guard before waiting, and the hot paths of `succeed` / `fail` are
//!   synchronous.
//! - The identity key is removed only by the slot that owns it
//!   (`Arc::ptr_eq`), so a late publish cannot evict a newer flight.
//! - A leader dropped without publishing releases the slot and wakes every
//!   follower with `ConnectFailed("connect cancelled")`.
//!
//! ## Lost-wakeup guard
//!
//! The follower creates the `Notified` future and calls `enable()` before
//! re-checking the outcome cell. A `notify_waiters()` that lands between
//! the first check and the await therefore has a registered waker to hit.

use crate::domain::error::DomainError;
use crate::domain::identity::ConnectIdentity;
use crate::domain::session::SessionEntity;
use crate::ports::connect_flight::ConnectFlightPort;
use crate::ports::flight_begin::FlightBegin;
use crate::ports::flight_leader::FlightLeader;
use crate::ports::flight_outcome_sink::FlightOutcomeSink;
use dashmap::DashMap;
use dashmap::mapref::entry::Entry;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::{Notify, OnceCell};

/// Slot owned by the leader while a flight is in flight.
#[derive(Debug, Default)]
struct FlightSlot {
    /// Write-once leader outcome. Set exactly once; later publishes no-op.
    outcome: OnceCell<Result<SessionEntity, DomainError>>,
    /// Wakes every registered follower when the outcome lands.
    notify: Notify,
    /// Registered followers. Test/observability counter only.
    waiters: AtomicUsize,
}

/// Leader-side publication handle. Owns the slot, the shared map and the
/// identity so the drop path can release exactly this flight.
#[derive(Debug)]
struct FlightLeaderSink {
    slot: Arc<FlightSlot>,
    flights: Arc<DashMap<ConnectIdentity, Arc<FlightSlot>>>,
    identity: ConnectIdentity,
}

impl FlightOutcomeSink for FlightLeaderSink {
    fn succeed(&self, session: &SessionEntity) {
        self.publish(Ok(session.clone()));
    }

    fn fail(&self, error: &DomainError) {
        self.publish(Err(error.clone()));
    }
}

impl FlightLeaderSink {
    /// Publish once, wake every follower and release the identity slot.
    ///
    /// The key removal compares `Arc::ptr_eq` so a stale drop cannot evict
    /// a flight that replaced this one.
    fn publish(&self, outcome: Result<SessionEntity, DomainError>) {
        if self.slot.outcome.set(outcome).is_err() {
            return;
        }
        self.slot.notify.notify_waiters();
        self.flights.remove_if(&self.identity, |_, current| {
            Arc::ptr_eq(current, &self.slot)
        });
    }
}

/// Lock-free single-flight guard over identity-keyed connects.
#[derive(Debug, Default)]
pub struct ConnectFlightAdapter {
    flights: Arc<DashMap<ConnectIdentity, Arc<FlightSlot>>>,
}

impl ConnectFlightAdapter {
    /// Build an empty adapter. The composition root holds one per process.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of followers currently registered for `identity`.
    ///
    /// Zero when no flight is in flight. Observability and test helper.
    #[must_use]
    pub fn waiter_count(&self, identity: &ConnectIdentity) -> usize {
        self.flights
            .get(identity)
            .map_or(0, |slot| slot.waiters.load(Ordering::Acquire))
    }
}

impl ConnectFlightPort for ConnectFlightAdapter {
    async fn begin(&self, identity: ConnectIdentity) -> FlightBegin {
        let entry = self.flights.entry(identity.clone());
        match entry {
            Entry::Occupied(occupied) => {
                let slot = Arc::clone(occupied.get());
                drop(occupied);
                wait_for_outcome(slot).await
            }
            Entry::Vacant(vacant) => {
                let slot = Arc::new(FlightSlot::default());
                vacant.insert(Arc::clone(&slot));
                FlightBegin::Leader(FlightLeader::new(Arc::new(FlightLeaderSink {
                    slot,
                    flights: Arc::clone(&self.flights),
                    identity,
                })))
            }
        }
    }
}

/// Wait for the leader's outcome without missing a wakeup.
///
/// The `Notified` future is created and enabled before the cell is
/// re-checked, so a publish that lands between the check and the await
/// still wakes this waiter.
async fn wait_for_outcome(slot: Arc<FlightSlot>) -> FlightBegin {
    slot.waiters.fetch_add(1, Ordering::AcqRel);
    let notified = slot.notify.notified();
    tokio::pin!(notified);
    notified.as_mut().enable();
    let outcome = if let Some(outcome) = slot.outcome.get() {
        outcome.clone()
    } else {
        notified.await;
        slot.outcome
            .get()
            .cloned()
            .unwrap_or_else(|| Err(DomainError::ConnectFailed("connect cancelled".to_string())))
    };
    slot.waiters.fetch_sub(1, Ordering::AcqRel);
    FlightBegin::Follower(outcome)
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests use unwrap/expect/panic for brevity (production code keeps the lints at forbid)"
)]
#[cfg(test)]
mod tests {
    use super::{ConnectFlightAdapter, FlightBegin};
    use crate::domain::address::Address;
    use crate::domain::error::DomainError;
    use crate::domain::identity::ConnectIdentity;
    use crate::domain::ids::SessionId;
    use crate::domain::session::SessionEntity;
    use crate::ports::connect_flight::ConnectFlightPort;
    use chrono::Utc;
    use futures::poll;
    use std::future::Future;
    use std::sync::Arc;
    use std::time::Duration;

    fn identity() -> ConnectIdentity {
        ConnectIdentity::new(
            Address::new("h.example.com".to_string(), 22).expect("address"),
            "alice".to_string(),
        )
    }

    fn session(id: &str) -> SessionEntity {
        SessionEntity {
            id: SessionId::new(id.to_string()),
            name: None,
            agent_id: None,
            address: Address::new("h.example.com".to_string(), 22).expect("address"),
            username: "alice".to_string(),
            connected_at: Utc::now(),
            default_timeout: Duration::from_secs(30),
            retry_attempts: 0,
            compression_enabled: true,
            last_health_check: None,
            healthy: None,
        }
    }

    fn block_on<F: Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap_or_else(|err| panic!("runtime: {err}"))
            .block_on(future)
    }

    #[test]
    fn leader_publishes_session_to_a_waiting_follower() {
        block_on(async {
            let adapter = Arc::new(ConnectFlightAdapter::new());
            let leader = adapter.begin(identity()).await;
            let FlightBegin::Leader(guard) = leader else {
                panic!("no leader")
            };
            let follow = adapter.begin(identity());
            tokio::pin!(follow);
            assert!(poll!(follow.as_mut()).is_pending());
            assert_eq!(adapter.waiter_count(&identity()), 1);
            guard.publish(Ok(&session("sess-leader")));
            match follow.await {
                FlightBegin::Follower(Ok(reused)) => assert_eq!(reused.id.as_str(), "sess-leader"),
                other => panic!("unexpected follower outcome: {other:?}"),
            }
            assert_eq!(adapter.waiter_count(&identity()), 0);
        });
    }

    #[test]
    fn leader_publishes_error_to_every_follower() {
        block_on(async {
            let adapter = Arc::new(ConnectFlightAdapter::new());
            let leader = adapter.begin(identity()).await;
            let FlightBegin::Leader(guard) = leader else {
                panic!("the first caller must lead");
            };
            let first = adapter.begin(identity());
            let second = adapter.begin(identity());
            tokio::pin!(first);
            tokio::pin!(second);
            assert!(poll!(first.as_mut()).is_pending());
            assert!(poll!(second.as_mut()).is_pending());

            guard.publish(Err(&DomainError::ConnectFailed("refused".to_string())));
            for follower in [first.await, second.await] {
                match follower {
                    FlightBegin::Follower(Err(err)) => {
                        assert_eq!(err, DomainError::ConnectFailed("refused".to_string()));
                    }
                    other => panic!("unexpected follower outcome: {other:?}"),
                }
            }
        });
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_dropped_leader_releases_the_slot() {
        let adapter = ConnectFlightAdapter::new();
        let leader = adapter.begin(identity()).await;
        let FlightBegin::Leader(guard) = leader else {
            panic!("the first caller must lead");
        };
        drop(guard);
        assert!(adapter.flights.is_empty(), "the drop must release the key");
        match adapter.begin(identity()).await {
            FlightBegin::Leader(_) => {}
            other => panic!("the next caller must lead again: {other:?}"),
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_dropped_leader_wakes_a_waiting_follower_with_cancelled() {
        let adapter = Arc::new(ConnectFlightAdapter::new());
        let leader = adapter.begin(identity()).await;
        let FlightBegin::Leader(guard) = leader else {
            panic!("the first caller must lead");
        };
        let follow = adapter.begin(identity());
        tokio::pin!(follow);
        assert!(poll!(follow.as_mut()).is_pending());
        drop(guard);
        match follow.await {
            FlightBegin::Follower(Err(err)) => {
                assert_eq!(
                    err,
                    DomainError::ConnectFailed("connect cancelled".to_string())
                );
            }
            other => panic!("unexpected follower outcome: {other:?}"),
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn completed_flight_leaves_the_map_empty() {
        let adapter = ConnectFlightAdapter::new();
        let leader = adapter.begin(identity()).await;
        let FlightBegin::Leader(guard) = leader else {
            panic!("the first caller must lead");
        };
        guard.publish(Ok(&session("sess-done")));
        assert!(adapter.flights.is_empty(), "a settled flight must not pin");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn different_identities_lead_independently() {
        let adapter = ConnectFlightAdapter::new();
        let first = adapter.begin(identity()).await;
        let other = ConnectIdentity::new(
            Address::new("h.example.com".to_string(), 2222).expect("address"),
            "alice".to_string(),
        );
        let second = adapter.begin(other).await;
        assert!(matches!(first, FlightBegin::Leader(_)));
        assert!(matches!(second, FlightBegin::Leader(_)));
        assert_eq!(adapter.flights.len(), 2);
    }
}
