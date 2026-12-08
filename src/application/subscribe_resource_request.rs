//! Inbound DTO. The peer handle is wrapped in [`Arc`] so the registry

use crate::ports::notifier::PeerHandle;
use std::sync::Arc;

/// Inbound DTO. The peer handle is wrapped in [`Arc`] so the registry
/// can keep its own clone alongside the use-case's.
#[derive(Debug, Clone)]
pub struct SubscribeResourceRequest {
    /// Caller-supplied URI.
    pub uri: String,
    /// Live peer handle the registry will use to fan out notifications.
    pub peer: Arc<dyn PeerHandle>,
}
