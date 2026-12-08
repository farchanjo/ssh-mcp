//! A single MCP peer's subscription to one resource URI.

use crate::adapters::subscription::legacy::ResourceKind;
use rmcp::Peer;
use rmcp::RoleServer;
use std::fmt;
/// A single MCP peer's subscription to one resource URI.
#[derive(Clone)]
pub struct SubscriberHandle {
    /// Stable identifier we use to address the peer in our registry.
    /// `Peer<RoleServer>` exposes no public id, so we generate a UUID at
    /// subscribe time and store both sides.
    pub peer_id: String,
    /// Live peer handle. Cloning the registry's snapshot also clones every
    /// `Peer<RoleServer>` (cheap — internally `mpsc::Sender` + `Arc`).
    pub peer: Peer<RoleServer>,
    /// Subscribed URI (e.g. `shell://abc/output`).
    pub uri: String,
    /// Resource scheme.
    pub kind: ResourceKind,
    /// Resource id portion of the URI (e.g. `abc`).
    pub resource_id: String,
}

impl fmt::Debug for SubscriberHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SubscriberHandle")
            .field("peer_id", &self.peer_id)
            .field("uri", &self.uri)
            .field("kind", &self.kind)
            .field("resource_id", &self.resource_id)
            .finish_non_exhaustive()
    }
}
