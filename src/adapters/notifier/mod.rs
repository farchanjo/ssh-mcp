//! [`crate::ports::notifier::NotifierPort`] adapters.
//!
//! - [`crate::adapters::notifier::rmcp_peer_handle::RmcpPeerHandle`] — concrete [`PeerHandle`]
//!   wrapping [`rmcp::Peer<RoleServer>`]. Registers itself in a shared
//!   lookup table on construction and unregisters on `Drop` so the
//!   matching [`crate::adapters::notifier::rmcp_notifier::RmcpNotifier`] can recover the underlying
//!   rmcp peer from a type-erased [`Arc<dyn PeerHandle>`] without breaking
//!   the port's dyn-safety constraints.
//!
//! The production notifier ([`crate::adapters::notifier::rmcp_notifier::RmcpNotifier`]) fans out
//! `notifications/resources/updated` over the rmcp transport. It lives in
//! [`rmcp_notifier`] beside the [`rmcp_peer::PeerTable`] it resolves through,
//! so the lookup and its only consumer share one module.
//!
//! Both adapters share the [`rmcp_peer::PeerTable`] so the notifier can
//! resolve [`crate::domain::peer_id::PeerId`] -> live rmcp peer in O(1) without
//! requiring [`crate::ports::notifier::PeerHandle`] to extend
//! [`std::any::Any`].
//!
//! [`PeerHandle`]: crate::ports::notifier::PeerHandle
//! [`Arc<dyn PeerHandle>`]: std::sync::Arc

pub mod rmcp_notifier;
pub mod rmcp_peer;
pub mod rmcp_peer_handle;
