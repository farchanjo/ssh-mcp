//! Subscription-administration use cases, grouped by purpose.
//!
//! Nine cold-path use cases that drive the Channel Mux / per-`SubId`
//! lane registry exposed by the
//! [`crate::ports::subscriber_lane::LaneAdmin`] port. Each use case is a
//! small one-method orchestration over `LaneAdmin` (and, for `Subscribe`,
//! the URI parser from [`crate::application::read_resource`]).
//!
//! The use cases intentionally bypass the peer-keyed
//! [`crate::ports::subscriber_registry::SubscriberRegistryAsync`] —
//! these tools manage lanes directly, returning the
//! [`crate::domain::subscription::SubId`] for the caller to drive instead
//! of attaching the lane to a transport peer. That keeps the wiring
//! decoupled from `Mcp-Session-Id` and lets the NDJSON daemon transport
//! (Phase 4) consume the lanes through the channel mux outbound sink.

pub mod filter;
pub mod query;
pub mod replay;
pub mod subscribe;
pub mod toggle;
pub mod unsubscribe;
