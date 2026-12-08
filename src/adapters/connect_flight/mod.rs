//! Single-flight adapter for `reuse=auto` connects.
//!
//! One [`connect_flight_adapter::FlightSlot`] per [`crate::domain::identity::ConnectIdentity`] lives in a `DashMap`; a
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

pub mod connect_flight_adapter;
