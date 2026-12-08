//! Async slice of the subscription registry.

use crate::domain::error::DomainError;
use crate::domain::peer_id::PeerId;
use crate::ports::notifier::PeerHandle;
use crate::ports::resource_kind::ResourceKind;
use crate::ports::subscribe_disposition::SubscribeDisposition;
use std::sync::Arc;

/// Async slice of the subscription registry. `subscribe` may spawn a
/// debouncer task on the runtime and is therefore async.
#[trait_variant::make(SubscriberRegistryAsync: Send)]
pub trait LocalSubscriberRegistryAsync: Sync {
    /// Register `peer` as a subscriber to `uri`.
    ///
    /// Returns whether the `(peer, uri)` entry was created or refreshed, so
    /// the caller can keep the lifecycle refcount per entry.
    ///
    /// # Errors
    ///
    /// Returns `DomainError::Storage` when the registry refuses the
    /// subscription (capacity exhaustion, internal lock poison, etc).
    async fn subscribe(
        &self,
        kind: ResourceKind,
        resource_id: String,
        uri: String,
        peer: Arc<dyn PeerHandle>,
    ) -> Result<SubscribeDisposition, DomainError>;

    /// Unregister `peer_id` from `uri`.
    ///
    /// Returns `true` when the peer was actually subscribed and has now been
    /// removed; `false` when the `(peer_id, uri)` pair was not found in the
    /// registry (idempotent no-op). Callers that drive lifecycle refcount
    /// bookkeeping MUST only call
    /// [`crate::ports::lifecycle_policy::LifecyclePolicyPort::on_unsubscribe`]
    /// when this returns `true` — calling it unconditionally causes a
    /// `sub_count` underflow on repeated unsubscribe.
    async fn unsubscribe(&self, peer_id: &PeerId, uri: &str) -> bool;

    /// Drop every subscription owned by `peer_id` across all URIs.
    async fn drop_peer(&self, peer_id: &PeerId);
}
