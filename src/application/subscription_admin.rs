//! Subscription-administration use cases, grouped by purpose.
//!
//! Nine cold-path use cases that drive the Channel Mux / per-`SubId`
//! lane registry exposed by the
//! [`crate::ports::lane_admin::LaneAdmin`] port. Each use case is a
//! small one-method orchestration over `LaneAdmin` (and, for `Subscribe`,
//! the URI parser from [`crate::application::read_resource`]).
//!
//! The use cases intentionally bypass the peer-keyed
//! [`crate::ports::local_subscriber_registry_async::SubscriberRegistryAsync`] —
//! these tools manage lanes directly, returning the
//! [`crate::domain::subscription::SubId`] for the caller to drive instead
//! of attaching the lane to a transport peer. That keeps the wiring
//! decoupled from `Mcp-Session-Id` and lets the NDJSON daemon transport
//! (Phase 4) consume the lanes through the channel mux outbound sink.

pub mod daemon_stats_outcome;
pub mod daemon_stats_use_case;
pub mod filter;
pub mod list_subs_outcome;
pub mod list_subs_request;
pub mod query;
pub mod replay;
pub mod replay_outcome;
pub mod replay_request;
pub mod resume_sub_use_case;
pub mod set_filter_outcome;
pub mod set_filter_request;
pub mod sub_stats_outcome;
pub mod sub_stats_request;
pub mod sub_stats_use_case;
pub mod sub_toggle_outcome;
pub mod sub_toggle_request;
pub mod subscribe;
pub mod subscribe_outcome;
pub mod subscribe_request;
pub mod toggle;
pub mod unsubscribe;
pub mod unsubscribe_outcome;
pub mod unsubscribe_request;
