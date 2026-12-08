//! Subscription registry port.
//!
//! Sync half (`SubscriberRegistryPort`) for read-only access and a
//! sync-only mutation surface used by use cases that subscribe /
//! unsubscribe peers. Operations that must `await` (e.g. spawning the
//! debouncer task) live in
//! [`crate::ports::local_subscriber_registry_async::LocalSubscriberRegistryAsync`].
//!
//! All sequence allocation and snapshot reads stay sync so the v3 lock-free
//! registry semantics carry over unchanged.

use crate::domain::peer_id::PeerId;
use crate::ports::resource_kind::ResourceKind;
use crate::ports::subscriber_snapshot::SubscriberSnapshot;

/// Sync, dyn-safe slice of the subscription registry.
///
/// Methods that "wake the debouncer" are sync because the v3 registry
/// implements them via `Notify::notify_one` (no `.await`).
pub trait SubscriberRegistryPort: Send + Sync + 'static {
    /// Allocate the next sequence number for `(kind, resource_id)`.
    fn next_seq(&self, kind: ResourceKind, resource_id: &str) -> u64;

    /// Read the latest allocated sequence number (`0` if never allocated).
    fn current_seq(&self, kind: ResourceKind, resource_id: &str) -> u64;

    /// Wake the debouncer for `(kind, resource_id)`. No-op when no
    /// subscribers exist.
    fn poke(&self, kind: ResourceKind, resource_id: &str);

    /// Record `bytes_added` newly produced bytes for `(kind, resource_id)`.
    ///
    /// ADR 0006 Amendment 1 — accumulates against the per-resource
    /// byte counter. When the counter crosses
    /// `SSH_NOTIFY_FLUSH_BYTES`, the registry forces an immediate
    /// debouncer flush (skipping the debounce sleep). When the
    /// threshold is `0` (disabled) or no debouncer is running for the
    /// resource, this is a near-zero-cost no-op (single relaxed
    /// `fetch_add`). Producers (russh shell stdout, async command
    /// stdout, SFTP transfer progress) call this every time they
    /// append to the resource's ring buffer.
    ///
    /// Default impl is a no-op so test fixtures and the legacy
    /// (Phase 1) adapter compile unchanged. The production
    /// [`crate::adapters::subscription::memory_registry::MemoryRegistry`]
    /// overrides this with the threshold + counter + `flush_now`
    /// pipeline.
    fn record_bytes(&self, _kind: ResourceKind, _resource_id: &str, _bytes_added: usize) {
        // No-op default. Production registry overrides; test stubs and
        // the legacy adapter inherit the no-op so they keep their v4
        // semantics.
    }

    /// ADR 0012 phase 9 — byte-tail variant. Producers that hold the
    /// real bytes in scope (shell PTY, command stdout/stderr, serial
    /// reader) call this so the registry can fan the raw tail out to
    /// every opt-in inline lane before feeding the debouncer.
    ///
    /// Default impl forwards to [`Self::record_bytes`] with the byte
    /// count only, preserving the v4 / Phase 4 semantics for stubs and
    /// the legacy adapter. The production `MemoryRegistry` overrides
    /// to also call the installed `LaneNotifierBridge`.
    fn record_tail_bytes(&self, kind: ResourceKind, resource_id: &str, bytes_added: &[u8]) {
        self.record_bytes(kind, resource_id, bytes_added.len());
    }

    /// Read back the accumulated raw tail recorded via
    /// [`Self::record_tail_bytes`] for `(kind, resource_id)`.
    ///
    /// Resource kinds that already serve their bytes through a
    /// dedicated [`crate::ports::output_stream::OutputStreamPort`]
    /// snapshot (shell, command) or a point-in-time entity snapshot
    /// with no byte stream (transfer, session) never call this.
    /// `forward://` events have neither — they are only ever fed
    /// through `record_tail_bytes` — so `resources/read` reads
    /// them back from here instead of only rendering a static entity
    /// snapshot (see BUG #3 / ADR 0012 phase 9 follow-up).
    ///
    /// Default impl returns an empty buffer so every existing test
    /// stub and the legacy (Phase 1) adapter keep compiling unchanged;
    /// the production `MemoryRegistry` overrides this to serve the
    /// accumulated `forward://` event tail.
    fn tail_snapshot(&self, _kind: ResourceKind, _resource_id: &str) -> bytes::Bytes {
        bytes::Bytes::new()
    }

    /// Decrement every peer cursor on `uri` by `bytes_dropped` (saturating).
    /// Called when the underlying ring buffer drops bytes from the head.
    fn compensate_truncation(&self, uri: &str, bytes_dropped: u64);

    /// Snapshot all subscribers currently bound to `uri`.
    fn snapshot_subscribers(&self, uri: &str) -> Vec<SubscriberSnapshot>;

    /// Read the current per-peer byte cursor for `(peer_id, uri)`.
    /// Returns `0` when no cursor has ever been allocated.
    fn peer_byte_cursor(&self, peer_id: &PeerId, uri: &str) -> u64;

    /// Advance the per-peer byte cursor for `(peer_id, uri)` to at least
    /// `target` (atomic max). Returns the cursor value AFTER the bump.
    fn advance_peer_cursor(&self, peer_id: &PeerId, uri: &str, target: u64) -> u64;

    /// Walk every subscriber and drop the ones whose transport has
    /// closed. Returns the number of peers dropped. Used by the
    /// [`crate::application::peer_gc`] use case as a periodic GC pass
    /// (rmcp 3.11 does not raise a peer-disconnect callback).
    fn sweep_peers(&self) -> usize;
}

#[cfg(test)]
mod tests {
    use super::SubscriberRegistryPort;
    use crate::ports::local_subscriber_registry_async::SubscriberRegistryAsync;

    fn _assert_sync_dyn_safe(_p: &dyn SubscriberRegistryPort) {}

    fn _assert_async_port<T: SubscriberRegistryAsync>() {}
}
