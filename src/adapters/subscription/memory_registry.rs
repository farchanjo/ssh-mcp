//! In-process [`SubscriberRegistryPort`] +
//! [`SubscriberRegistryAsync`] implementation.
//!
//! Direct port of the legacy
//! [`crate::adapters::subscription::legacy::SubscriptionRegistry`]
//! semantics with two changes for the v4 hexagonal layout:
//!
//! 1. **No global singleton.** The registry is instantiated by the
//!    composition root and shared as `Arc<MemoryRegistry<N>>`.
//! 2. **Notifier injection.** The debouncer task previously called the
//!    rmcp peer directly through the `SUBSCRIPTION_REGISTRY` global. The
//!    v4 task now drives the injected [`NotifierPort`] adapter, which is
//!    monomorphised at construction time so the registry stays free of
//!    rmcp-specific types.
//!
//! ## Backpressure semantics (preserved verbatim from v3)
//!
//! - **Sequence numbers** — every `(kind, resource_id)` carries an
//!   [`AtomicU64`]; [`MemoryRegistry::next_seq`] allocates monotonically
//!   from `1`, [`MemoryRegistry::current_seq`] reads the latest value.
//! - **Debouncer** — the first subscriber for `(kind, resource_id)`
//!   spawns a task that coalesces wakeups in
//!   `notify_debounce_ms()` ms windows, force-flushes every
//!   `force_flush_ms()` ms, and emits a keepalive every
//!   `notify_keepalive_secs()` s.
//! - **Cursors** — [`PeerProgress`] holds `(byte_cursor, last_seq_seen)`
//!   for each `(peer_id, uri)` pair. `compensate_truncation` decrements
//!   every cursor on a URI by the dropped byte count (saturating).
//! - **Peer GC** — [`MemoryRegistry::sweep_peers`] walks the
//!   subscribers, asks each [`PeerHandle::is_closed`], and drops the
//!   ones whose transport has gone away.

use crate::adapters::config::internal::{
    flush_now_ms, force_flush_ms, notify_debounce_ms, notify_flush_bytes, notify_keepalive_secs,
    subs_total_cap, subs_uri_cap,
};
use crate::adapters::subscription::flush_state::FlushState;
use crate::adapters::subscription::memory_peer_progress::PeerProgress;
use crate::domain::error::DomainError;
use crate::domain::peer_id::PeerId;
use crate::domain::subscription::SubId;
use crate::ports::local_subscriber_registry_async::SubscriberRegistryAsync;
use crate::ports::notifier::DebouncerActivator;
use crate::ports::notifier::LaneNotifierBridge;
use crate::ports::notifier::NotifierPort;
use crate::ports::notifier::PeerHandle;
use crate::ports::notifier::ProducerForwarder;
use crate::ports::resource_kind::ResourceKind;
use crate::ports::subscribe_disposition::SubscribeDisposition;
use crate::ports::subscriber_registry::SubscriberRegistryPort;
use crate::ports::subscriber_snapshot::SubscriberSnapshot;
use arc_swap::ArcSwap;
use bytes::Bytes;
use dashmap::DashMap;
use dashmap::mapref::entry::{Entry, OccupiedEntry};
use std::array;
use std::collections::HashSet;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;
use tokio::runtime::Handle;
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tokio::time::{self, Instant, Interval, MissedTickBehavior, interval};
use tracing::debug;
use uuid::Uuid;

/// Internal subscriber record stored per URI.
#[derive(Clone)]
struct Subscriber {
    /// Stable peer identifier (mirrored from `peer.id()`; cached here so
    /// snapshots and removals do not need a virtual call).
    peer_id: PeerId,
    /// v5 Phase 2: per-call subscriber id minted at `subscribe` time.
    /// Lets a single peer fan out to N independent consumers — see
    /// [ADR 0004](../docs/adr/0004-channel-mux-fairness.md).
    sub_id: SubId,
    /// Live peer handle. Cloning the registry's snapshot also clones every
    /// `Arc<dyn PeerHandle>` (cheap pointer bump).
    peer: Arc<dyn PeerHandle>,
    /// Resource scheme.
    kind: ResourceKind,
    /// Resource id portion of the URI.
    resource_id: String,
}

impl fmt::Debug for Subscriber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Subscriber")
            .field("peer_id", &self.peer_id)
            .field("sub_id", &self.sub_id)
            .field("kind", &self.kind)
            .field("resource_id", &self.resource_id)
            .finish_non_exhaustive()
    }
}

type ResourceKey = (ResourceKind, String);
type PeerUriKey = (PeerId, String);
type SubUriKey = (SubId, String);

/// Ceiling on the accumulated `forward://<id>/events` tail buffer
/// (BUG #3 fix). Oldest events are head-truncated once the cap is
/// crossed, mirroring the shell/serial ring-buffer truncation idiom.
/// Forward lifecycle events are short text lines (`"accepted 1.2.3.4:5555"`
/// etc.) emitted at connection cadence, not bulk byte-stream throughput,
/// so this ceiling is generous without risking unbounded growth.
const FORWARD_EVENT_TAIL_CAP: usize = 64 * 1024;

/// Query installed by the composition root: `true` when at least one lane is
/// bound to the URI. A registry without one treats the peer list as the only
/// consumer kind.
pub type LanePresence = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// In-process [`SubscriberRegistryPort`] +
/// [`SubscriberRegistryAsync`] adapter.
///
/// `N` is the concrete [`NotifierPort`] adapter the debouncer fans out
/// over. Pinned at construction; the registry is monomorphised once per
/// process so it stays free of dyn-async overhead.
pub struct MemoryRegistry<N> {
    /// `uri` -> list of subscribers.
    subscribers: DashMap<String, Vec<Subscriber>>,
    /// `(peer_id, uri)` -> shared cursor state. v4 backward-compat
    /// keying — kept so the rmcp `resources/read?cursor=auto` path
    /// keeps working without protocol changes.
    peer_progress: DashMap<PeerUriKey, Arc<PeerProgress>>,
    /// `(sub_id, uri)` -> shared cursor state. v5 Phase 2 keying —
    /// the [`SubId`] lets one peer fan out to N independent
    /// subscribers, each with its own cursor (see ADR 0004).
    sub_progress: DashMap<SubUriKey, Arc<PeerProgress>>,
    /// `(kind, resource_id)` -> running debouncer task.
    debounce_tasks: DashMap<ResourceKey, JoinHandle<()>>,
    /// `kind[index()]` -> `resource_id` -> sequence counter.
    sequence_counters: [DashMap<String, Arc<AtomicU64>>; ResourceKind::COUNT],
    /// `kind[index()]` -> `resource_id` -> wakeup notify shared with the
    /// debouncer.
    wakers: [DashMap<String, Arc<Notify>>; ResourceKind::COUNT],
    /// `kind[index()]` -> `resource_id` -> immediate-flush notify shared
    /// with the debouncer. ADR 0006 Amendment 1 — fired by
    /// [`MemoryRegistry::record_bytes`] when the per-resource byte
    /// counter crosses the configured threshold. Distinct from
    /// `wakers` so the debouncer can branch on the wakeup kind and
    /// skip the debounce sleep.
    flush_now: [DashMap<String, Arc<Notify>>; ResourceKind::COUNT],
    /// `kind[index()]` -> `resource_id` -> pending-work gate.
    /// `Relaxed` counter — this is a coalescing hint, not a
    /// synchronisation primitive. See ADR 0006 Amendment 1.
    bytes_since_flush: [DashMap<String, Arc<FlushState>>; ResourceKind::COUNT],
    /// `kind[index()]` -> `resource_id` -> accumulated raw event tail
    /// (BUG #3 fix). Only populated for [`ResourceKind::Forward`] —
    /// shell/command already keep their byte history behind
    /// [`crate::ports::output_stream::OutputStreamPort`] and don't need a
    /// second copy here. Capped at [`FORWARD_EVENT_TAIL_CAP`]; read back
    /// via [`SubscriberRegistryPort::tail_snapshot`].
    event_tails: [DashMap<String, Arc<ArcSwap<Bytes>>>; ResourceKind::COUNT],
    /// Cached byte-threshold (`SSH_NOTIFY_FLUSH_BYTES`). Resolved
    /// once at construction so the per-`record_bytes` path stays
    /// lock-free. `0` disables byte-threshold entirely.
    flush_bytes_threshold: usize,
    /// ADR 0006 Amendment 1 — process-wide count of broadcasts
    /// triggered by the byte-threshold branch. Surfaced via
    /// `sub_stats_all`. Wire-compat: also returned by
    /// [`MemoryRegistry::byte_flush_total`].
    byte_triggered_flushes: AtomicU64,
    /// Notifier the debouncer fans out over.
    notifier: Arc<N>,
    /// Per-URI subscriber cap (`SSH_MAX_SUBS_PER_URI`). When the cap
    /// is exceeded the next [`Self::insert_subscriber`] returns
    /// [`DomainError::MaxSubsPerUriExceeded`] without mutating any
    /// shared state.
    max_per_uri: u16,
    /// Process-wide subscriber cap (`SSH_MAX_SUBS_TOTAL`). Same
    /// semantics — refused inserts surface
    /// [`DomainError::MaxSubsTotalExceeded`].
    max_total: u16,
    /// Self-reference used by the debouncer task so the async port impl
    /// can still spawn it from `&self`. Set once at construction via
    /// [`Arc::new_cyclic`] and never overwritten.
    self_ref: Weak<Self>,
    /// Optional lane-fanout bridge installed by the composition root.
    /// Wakes up `sub_open` lanes from the legacy URI broadcast
    /// path so stdio/HTTP transports get push delivery without a
    /// dedicated channel-mux drain task. Lock-free swap via
    /// [`ArcSwap`].
    lane_bridge: ArcSwap<Option<Arc<dyn LaneNotifierBridge>>>,
    /// Optional lane-presence query installed by the composition root.
    /// Consulted by [`Self::release_idle_uri`] and by the pre-spawn
    /// check so a lane counts as a consumer. `None` on a hand-built
    /// registry, which then follows the peer list alone.
    lane_presence: ArcSwap<Option<LanePresence>>,
}

impl<N> fmt::Debug for MemoryRegistry<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MemoryRegistry")
            .field("subscribers_uris", &self.subscribers.len())
            .field("debounce_tasks", &self.debounce_tasks.len())
            .field(
                "sequence_counters",
                &self
                    .sequence_counters
                    .iter()
                    .map(DashMap::len)
                    .sum::<usize>(),
            )
            .finish_non_exhaustive()
    }
}

impl<N> MemoryRegistry<N>
where
    N: NotifierPort + Send + Sync + 'static,
{
    /// Build a fresh empty registry with caps disabled (every cap set
    /// to [`u16::MAX`]). Convenience used by tests and adapters that
    /// rely on a different bookkeeping layer to enforce capacity.
    ///
    /// The returned [`Arc`] is the only valid handle — the registry
    /// captures a [`Weak`] back-reference to itself so the async port
    /// impl can spawn the debouncer task from `&self`.
    #[must_use]
    pub fn new(notifier: Arc<N>) -> Arc<Self> {
        Self::with_caps(notifier, u16::MAX, u16::MAX)
    }

    /// Build a fresh registry resolving the per-URI / total caps from
    /// the production env vars (`SSH_MAX_SUBS_PER_URI`,
    /// `SSH_MAX_SUBS_TOTAL`). Used by the composition root so the
    /// v4-compat subscribe surface enforces the same caps the v5
    /// subscriber-lane adapter does.
    #[must_use]
    pub fn from_env(notifier: Arc<N>) -> Arc<Self> {
        Self::with_caps(notifier, subs_uri_cap(), subs_total_cap())
    }

    /// Build a fresh registry with explicit caps. `max_per_uri` is the
    /// per-URI ceiling; `max_total` is the process-wide ceiling. Both
    /// are zero-clamped to `1` so a misconfigured env never accidentally
    /// blocks every subscribe.
    #[must_use]
    pub fn with_caps(notifier: Arc<N>, max_per_uri: u16, max_total: u16) -> Arc<Self> {
        Self::build(notifier, max_per_uri, max_total, notify_flush_bytes())
    }

    /// Build with an explicit byte-threshold. The self-referential `Weak`
    /// blocks [`Arc::get_mut`], so the tests build through here.
    #[cfg(test)]
    pub(crate) fn with_flush_bytes_threshold(notifier: Arc<N>, threshold: usize) -> Arc<Self> {
        Self::build(notifier, u16::MAX, u16::MAX, threshold)
    }

    fn build(
        notifier: Arc<N>,
        max_per_uri: u16,
        max_total: u16,
        flush_bytes_threshold: usize,
    ) -> Arc<Self> {
        let per_uri = max_per_uri.max(1);
        let total = max_total.max(1);
        Arc::new_cyclic(|weak| Self {
            subscribers: DashMap::new(),
            peer_progress: DashMap::new(),
            sub_progress: DashMap::new(),
            debounce_tasks: DashMap::new(),
            sequence_counters: array::from_fn(|_| DashMap::new()),
            wakers: array::from_fn(|_| DashMap::new()),
            flush_now: array::from_fn(|_| DashMap::new()),
            bytes_since_flush: array::from_fn(|_| DashMap::new()),
            event_tails: array::from_fn(|_| DashMap::new()),
            flush_bytes_threshold,
            byte_triggered_flushes: AtomicU64::new(0),
            notifier,
            max_per_uri: per_uri,
            max_total: total,
            self_ref: Weak::clone(weak),
            lane_bridge: ArcSwap::from_pointee(None),
            lane_presence: ArcSwap::from_pointee(None),
        })
    }

    /// Install (or replace) the lane-fanout bridge. The bridge is
    /// consulted by [`broadcast`] after the legacy peer fan-out so
    /// `sub_open`-created lanes also receive push notifications
    /// on stdio/HTTP transports.
    pub fn install_lane_bridge(&self, bridge: Arc<dyn LaneNotifierBridge>) {
        self.lane_bridge.store(Arc::new(Some(bridge)));
    }

    /// Install (or replace) the lane-presence query. Installed by the
    /// composition root beside [`Self::install_lane_bridge`]; a registry
    /// without it follows the peer list alone.
    pub fn install_lane_presence(&self, presence: LanePresence) {
        self.lane_presence.store(Arc::new(Some(presence)));
    }

    /// `true` when neither consumer kind is present. `presence` is the query
    /// the caller loaded once for this decision; without one the peer list is
    /// the only kind, which keeps the pre-feature behavior.
    fn consumers_empty(
        &self,
        uri: &str,
        presence: Option<&(dyn Fn(&str) -> bool + Send + Sync)>,
    ) -> bool {
        let peers_empty = self
            .subscribers
            .get(uri)
            .is_none_or(|entry| entry.value().is_empty());
        presence.map_or(peers_empty, |query| peers_empty && !query(uri))
    }

    /// Stop the debouncer of `uri` when both consumer kinds are empty.
    ///
    /// Takes the `debounce_tasks` entry, evaluates the consumers under that
    /// shard guard, and removes the wakeup maps before the entry so a
    /// concurrent [`Self::ensure_debouncer`] waits on the same entry and
    /// rebuilds all of them together. Without a presence query the peer list
    /// is the only consumer kind, which is the pre-feature behavior.
    pub fn release_idle_uri(&self, uri: &str) {
        let Some((kind, id)) = parse_uri(uri) else {
            return;
        };
        let key = (kind, id.clone());
        let entry = self.debounce_tasks.entry(key);
        if matches!(&entry, Entry::Vacant(_)) {
            return;
        }
        let presence = self.lane_presence.load_full();
        if !self.consumers_empty(uri, presence.as_deref()) {
            return;
        }
        if let Entry::Occupied(occupied) = entry {
            self.remove_debouncer(kind, &id, occupied);
        }
    }

    fn remove_debouncer(
        &self,
        kind: ResourceKind,
        id: &str,
        occupied: OccupiedEntry<'_, ResourceKey, JoinHandle<()>>,
    ) {
        // The wakeup maps go first, while the entry guard still holds the
        // shard: a concurrent `ensure_debouncer` waits on that shard, then
        // finds the entry vacant and rebuilds all four entries together.
        self.wakers[kind.index()].remove(id);
        self.flush_now[kind.index()].remove(id);
        self.bytes_since_flush[kind.index()].remove(id);
        occupied.remove().abort();
    }

    /// Stop the debouncer of `uri` regardless of the remaining consumer
    /// count. [`Self::release_idle_uri`] is the consumer-counted
    /// variant; the resource-end operation uses this one because a
    /// terminal resource stops its timer even when a lane is still bound.
    fn force_stop_uri(&self, uri: &str) {
        let Some((kind, id)) = parse_uri(uri) else {
            return;
        };
        let entry = self.debounce_tasks.entry((kind, id.clone()));
        if let Entry::Occupied(occupied) = entry {
            self.remove_debouncer(kind, &id, occupied);
        }
    }

    /// Collect the distinct peer ids subscribed to `uri`. The shard guard
    /// is dropped before the returned vector is used.
    fn peers_for_uri(&self, uri: &str) -> Vec<PeerId> {
        self.subscribers.get(uri).map_or_else(Vec::new, |entry| {
            let mut peers: Vec<PeerId> = entry
                .value()
                .iter()
                .map(|subscriber| subscriber.peer_id.clone())
                .collect();
            peers.sort_by(|left, right| left.as_str().cmp(right.as_str()));
            peers.dedup();
            peers
        })
    }

    /// Lane-close hook: drop the closed lane's `sub_progress` entry and
    /// `peer_progress` only when the peer has no other lane and no peer
    /// subscription on `uri`; then release the debouncer when both
    /// consumer kinds are gone.
    ///
    /// Reached from the lane adapter's close sink so a `sub_close` (or an
    /// expiry close) does not leave a `(peer, uri)` cursor for the
    /// process lifetime.
    pub fn on_lane_closed(
        &self,
        sub_id: &SubId,
        uri: &str,
        peer_id: Option<&PeerId>,
        peer_has_other_lane: bool,
    ) {
        self.sub_progress.remove(&(sub_id.clone(), uri.to_string()));
        if let Some(peer_id) = peer_id
            && !peer_has_other_lane
            && !self
                .subscribers
                .get(uri)
                .is_some_and(|entry| entry.value().iter().any(|sub| &sub.peer_id == peer_id))
        {
            self.peer_progress
                .remove(&(peer_id.clone(), uri.to_string()));
        }
        self.release_idle_uri(uri);
    }

    /// Remove every per-resource map entry of `(kind, id)` and every
    /// cursor keyed by `uri`. Unlike [`Self::release_idle_uri`] this
    /// also drops `sequence_counters` and `event_tails`, because the
    /// resource is terminal and will not produce again.
    fn remove_resource_state(&self, kind: ResourceKind, id: &str, uri: &str) {
        self.bytes_since_flush[kind.index()].remove(id);
        self.sequence_counters[kind.index()].remove(id);
        self.event_tails[kind.index()].remove(id);
        self.peer_progress.retain(|key, _| key.1 != uri);
        self.sub_progress.retain(|key, _| key.1 != uri);
    }

    /// End the terminal resource `(kind, id)`.
    ///
    /// Spawns [`Self::finish_resource`] on the current runtime so the
    /// sync producer call sites stay sync. Outside a runtime the call is a
    /// no-op instead of a panic (P-03).
    pub fn end_resource(&self, kind: ResourceKind, id: &str) {
        let Ok(handle) = Handle::try_current() else {
            return;
        };
        let Some(registry) = self.self_ref.upgrade() else {
            return;
        };
        let id = id.to_string();
        handle.spawn(async move { registry.finish_resource(kind, &id).await });
    }

    /// Run the resource-end operation for `(kind, id)`: one final
    /// broadcast when a window is pending, close of every bound lane, drop
    /// of every peer subscription, stop of the debouncer and removal of
    /// every per-resource map entry.
    ///
    /// Idempotent and race-safe: the second call snapshots a clean window,
    /// an empty lane list and empty peer list, and the removals are
    /// no-ops. No map guard is held across an `.await`.
    pub async fn finish_resource(&self, kind: ResourceKind, id: &str) {
        let uri = format_uri(kind, id);
        // Read-only lookup: a quiet or already-finished resource must not
        // lazily insert a `FlushState` only to remove it below.
        let (dirty, bytes) = self.bytes_since_flush[kind.index()]
            .get(id)
            .map_or((false, 0), |state| state.take());
        debug!("finish resource uri={uri} dirty={dirty} bytes={bytes}");
        if dirty || bytes > 0 {
            let Some(registry) = self.self_ref.upgrade() else {
                return;
            };
            broadcast(&registry, &uri, bytes).await;
        }
        let bridge = self.lane_bridge.load_full();
        if let Some(bridge) = bridge.as_ref() {
            bridge.close_lanes(&uri).await;
            bridge.remove_inline_channel(&uri);
        }
        for peer in self.peers_for_uri(&uri) {
            self.unsubscribe_sync(&peer, &uri);
        }
        self.force_stop_uri(&uri);
        self.remove_resource_state(kind, id, &uri);
        // A consumer that arrived while the cleanup ran keeps a task; give
        // it a fresh one bound to the state this call just removed.
        let presence = self.lane_presence.load_full();
        if !self.consumers_empty(&uri, presence.as_deref()) {
            self.ensure_debouncer(kind, id);
        }
    }

    /// Get-or-create the cursor entry for `(sub_id, uri)`. Phase 2
    /// per-`SubId` cursor — the v4 `(peer_id, uri)` cursor stays
    /// available via [`Self::peer_progress`].
    #[must_use]
    pub fn sub_progress(&self, sub_id: &SubId, uri: &str) -> Arc<PeerProgress> {
        let key = (sub_id.clone(), uri.to_string());
        if let Some(entry) = self.sub_progress.get(&key) {
            return Arc::clone(entry.value());
        }
        let progress = Arc::new(PeerProgress::default());
        self.sub_progress
            .entry(key)
            .or_insert_with(|| Arc::clone(&progress));
        progress
    }

    /// Read the current per-`SubId` byte cursor for `(sub_id, uri)`.
    /// Returns `0` when no cursor has ever been allocated.
    #[must_use]
    pub fn sub_byte_cursor(&self, sub_id: &SubId, uri: &str) -> u64 {
        self.sub_progress
            .get(&(sub_id.clone(), uri.to_string()))
            .map_or(0, |entry| entry.byte_cursor.load(Ordering::Relaxed))
    }

    /// Advance the per-`SubId` byte cursor for `(sub_id, uri)` to at
    /// least `target` (atomic max). Returns the cursor value AFTER
    /// the bump.
    #[must_use]
    pub fn advance_sub_cursor(&self, sub_id: &SubId, uri: &str, target: u64) -> u64 {
        let progress = self.sub_progress(sub_id, uri);
        progress.byte_cursor.fetch_max(target, Ordering::Relaxed);
        progress.byte_cursor.load(Ordering::Relaxed)
    }

    /// Look up the `sub_id` of the most recent `(peer, uri)`
    /// subscription. Used by the v5 application layer to surface the
    /// synthesised [`SubId`] via `_meta.sub_id` on the legacy
    /// `resources/subscribe` path.
    #[must_use]
    pub fn sub_id_for(&self, peer_id: &PeerId, uri: &str) -> Option<SubId> {
        self.subscribers.get(uri).and_then(|entry| {
            entry
                .value()
                .iter()
                .find(|s| &s.peer_id == peer_id)
                .map(|s| s.sub_id.clone())
        })
    }

    /// Get-or-create the cursor entry for `(peer_id, uri)`.
    #[must_use]
    pub fn peer_progress(&self, peer_id: &PeerId, uri: &str) -> Arc<PeerProgress> {
        let key = (peer_id.clone(), uri.to_string());
        if let Some(entry) = self.peer_progress.get(&key) {
            return Arc::clone(entry.value());
        }
        let progress = Arc::new(PeerProgress::default());
        self.peer_progress
            .entry(key)
            .or_insert_with(|| Arc::clone(&progress));
        progress
    }

    /// Append `bytes_added` to the `(Forward, resource_id)` event-tail
    /// accumulator, head-truncating once [`FORWARD_EVENT_TAIL_CAP`] is
    /// crossed (BUG #3 fix — mirrors the shell/serial ring-buffer
    /// truncation idiom via `ArcSwap::rcu`).
    fn append_event_tail(&self, resource_id: &str, bytes_added: &[u8]) {
        let entry = self.event_tails[ResourceKind::Forward.index()]
            .entry(resource_id.to_string())
            .or_insert_with(|| Arc::new(ArcSwap::from_pointee(Bytes::new())));
        let slot = Arc::clone(entry.value());
        drop(entry);
        slot.rcu(|current| {
            let mut combined = Vec::with_capacity(current.len() + bytes_added.len());
            combined.extend_from_slice(current);
            combined.extend_from_slice(bytes_added);
            if combined.len() > FORWARD_EVENT_TAIL_CAP {
                let excess = combined.len() - FORWARD_EVENT_TAIL_CAP;
                combined.drain(..excess);
            }
            Bytes::from(combined)
        });
    }

    fn sequence_counter(&self, kind: ResourceKind, id: &str) -> Arc<AtomicU64> {
        let map = &self.sequence_counters[kind.index()];
        if let Some(entry) = map.get(id) {
            return Arc::clone(entry.value());
        }
        let counter = Arc::new(AtomicU64::new(0));
        let inserted = map
            .entry(id.to_string())
            .or_insert_with(|| Arc::clone(&counter));
        Arc::clone(inserted.value())
    }

    /// Get-or-create the pending-work gate of `(kind, id)`.
    fn flush_state(&self, kind: ResourceKind, id: &str) -> Arc<FlushState> {
        let map = &self.bytes_since_flush[kind.index()];
        if let Some(entry) = map.get(id) {
            return Arc::clone(entry.value());
        }
        let state = Arc::new(FlushState::new());
        let inserted = map
            .entry(id.to_string())
            .or_insert_with(|| Arc::clone(&state));
        Arc::clone(inserted.value())
    }

    #[allow(
        clippy::too_many_lines,
        reason = "lazy-insert + spawn + bookkeeping; extracting helpers fragments a single linear init"
    )]
    fn ensure_debouncer(&self, kind: ResourceKind, resource_id: &str) {
        let key = (kind, resource_id.to_string());
        let entry = self.debounce_tasks.entry(key);
        if matches!(&entry, Entry::Occupied(_)) {
            return;
        }
        // Decide before spawning: with a presence query installed, an opener
        // whose consumer already left must not spawn a task it would abort at
        // once. Every caller registers its consumer before it calls here.
        let uri = format_uri(kind, resource_id);
        let presence = self.lane_presence.load_full();
        if presence.is_some() && self.consumers_empty(&uri, presence.as_deref()) {
            return;
        }
        let Some(registry) = self.self_ref.upgrade() else {
            // Composition root has dropped the only `Arc` — nothing to do.
            debug!("ensure_debouncer: registry already dropped");
            return;
        };
        let waker = Arc::new(Notify::new());
        let flush_now = Arc::new(Notify::new());
        // Reuse the existing gate when the producer already wrote bytes
        // pre-subscribe (lazy-inserted by `record_bytes`/`poke`).
        // Overwriting would lose the pre-subscribe accumulation and
        // leave `bytes_sent` permanently lagging real producer wire.
        let state = self.flush_state(kind, resource_id);
        self.wakers[kind.index()].insert(resource_id.to_string(), Arc::clone(&waker));
        self.flush_now[kind.index()].insert(resource_id.to_string(), Arc::clone(&flush_now));
        let cfg = DebouncerConfig {
            debounce_ms: notify_debounce_ms(),
            force_flush_ms: force_flush_ms(),
            keepalive_s: notify_keepalive_secs(),
            cooldown_ms: flush_now_ms(),
        };
        let channels = DebouncerChannels {
            waker,
            flush_now,
            state,
        };
        let task = tokio::spawn(debouncer_task(registry, uri, channels, cfg));
        entry.insert(task);
    }

    /// Sync flavour of `drop_peer` used by `sweep_peers` (which is
    /// itself sync). The async [`SubscriberRegistryAsync::drop_peer`]
    /// just delegates here.
    fn drop_peer_sync(&self, peer_id: &PeerId) {
        let uris = uris_for_peer(&self.subscribers, peer_id);
        for uri in uris {
            self.unsubscribe_sync(peer_id, &uri);
        }
    }

    /// Sync flavour of `unsubscribe` shared by both the async port impl
    /// and `drop_peer_sync`.
    ///
    /// Returns `true` when the peer was actually subscribed and its entry
    /// was removed; `false` when the `(peer_id, uri)` pair was not
    /// present (idempotent no-op). Callers that drive lifecycle refcount
    /// bookkeeping MUST gate `on_unsubscribe` on this return value to
    /// avoid a `sub_count` underflow on repeated unsubscribe.
    fn unsubscribe_sync(&self, peer_id: &PeerId, uri: &str) -> bool {
        // Snapshot the sub_ids attached to the peer on this URI so
        // we can clear matching `(sub_id, uri)` cursors after the
        // peer has been removed.
        let sub_ids: Vec<SubId> = self
            .subscribers
            .get(uri)
            .map(|entry| {
                entry
                    .value()
                    .iter()
                    .filter(|s| &s.peer_id == peer_id)
                    .map(|s| s.sub_id.clone())
                    .collect()
            })
            .unwrap_or_default();
        // `sub_ids` is non-empty iff the peer had at least one slot on
        // this URI — capture it before the retain mutates the vec.
        let was_subscribed = !sub_ids.is_empty();
        let became_empty = self.subscribers.get_mut(uri).is_some_and(|mut entry| {
            entry.retain(|s| &s.peer_id != peer_id);
            entry.is_empty()
        });
        if became_empty {
            self.subscribers.remove(uri);
            self.release_idle_uri(uri);
        }
        self.peer_progress
            .remove(&(peer_id.clone(), uri.to_string()));
        for sub_id in sub_ids {
            self.sub_progress.remove(&(sub_id, uri.to_string()));
        }
        was_subscribed
    }

    /// v5 Phase 2 entry point — register a peer with an
    /// already-minted `sub_id` (typically synthesised by the
    /// [`crate::adapters::subscription::subscriber_lane::SubscriberLaneAdapter`]).
    /// Returns the same `sub_id` so the use case can echo it back via
    /// `_meta.sub_id` on the `resources/subscribe` response.
    ///
    /// # Errors
    ///
    /// - [`DomainError::MaxSubsPerUriExceeded`] when the per-URI cap is
    ///   exhausted (already at `SSH_MAX_SUBS_PER_URI`).
    /// - [`DomainError::MaxSubsTotalExceeded`] when the global cap is
    ///   exhausted (already at `SSH_MAX_SUBS_TOTAL`).
    pub fn subscribe_known_id(
        &self,
        kind: ResourceKind,
        resource_id: &str,
        uri: &str,
        peer: Arc<dyn PeerHandle>,
        sub_id: SubId,
    ) -> Result<SubId, DomainError> {
        let (first, _) = self.insert_subscriber(kind, resource_id, uri, peer, sub_id.clone())?;
        if first {
            self.ensure_debouncer(kind, resource_id);
        }
        Ok(sub_id)
    }

    /// Total live subscribers across every URI. Used by the global
    /// cap check and exposed on the public API for tests / metrics.
    #[must_use]
    pub fn total_subscribers(&self) -> usize {
        self.subscribers.iter().map(|e| e.value().len()).sum()
    }

    /// Live subscribers on `uri`. `0` for unknown URIs.
    #[must_use]
    pub fn subscribers_for_uri(&self, uri: &str) -> usize {
        self.subscribers
            .get(uri)
            .map_or(0, |entry| entry.value().len())
    }

    /// Process-wide count of byte-threshold-triggered broadcasts
    /// (ADR 0006 Amendment 1). Used by `sub_stats_all` to surface
    /// the cross-resource flush rate to the LLM.
    #[must_use]
    pub fn byte_flush_total(&self) -> u64 {
        self.byte_triggered_flushes.load(Ordering::Relaxed)
    }

    /// Cached byte-threshold (`SSH_NOTIFY_FLUSH_BYTES`). `0` means
    /// disabled.
    #[must_use]
    pub const fn flush_bytes_threshold(&self) -> usize {
        self.flush_bytes_threshold
    }

    #[cfg(test)]
    pub(crate) fn has_debouncer(&self, kind: ResourceKind, resource_id: &str) -> bool {
        self.debounce_tasks
            .contains_key(&(kind, resource_id.to_string()))
    }

    /// Test-only cursor-map length probe; the maps are private.
    #[cfg(test)]
    pub(crate) fn peer_progress_len(&self) -> usize {
        self.peer_progress.len()
    }

    /// Test-only cursor-map length probe; the maps are private.
    #[cfg(test)]
    pub(crate) fn sub_progress_len(&self) -> usize {
        self.sub_progress.len()
    }

    /// Pre-check the per-URI / total caps for a peer that wants to
    /// attach to `uri`. Returns `Ok` when the peer already has a slot
    /// on the URI (re-subscribe is idempotent — refresh-in-place
    /// preserves the slot count).
    fn check_capacity(&self, uri: &str, peer_id: &PeerId) -> Result<(), DomainError> {
        let max_per_uri = usize::from(self.max_per_uri);
        let max_total = usize::from(self.max_total);
        let entry = self.subscribers.get(uri);
        let already_has_slot = entry
            .as_ref()
            .is_some_and(|e| e.value().iter().any(|s| &s.peer_id == peer_id));
        let uri_count = entry.as_ref().map_or(0, |e| e.value().len());
        drop(entry);
        // Re-subscribe by an existing peer is allowed — it refreshes
        // the live `Peer` handle without growing the subscriber list.
        if already_has_slot {
            return Ok(());
        }
        if uri_count >= max_per_uri {
            return Err(DomainError::MaxSubsPerUriExceeded {
                uri: uri.to_string(),
                limit: self.max_per_uri,
            });
        }
        if self.total_subscribers() >= max_total {
            return Err(DomainError::MaxSubsTotalExceeded {
                limit: self.max_total,
            });
        }
        Ok(())
    }

    /// Sync flavour of `subscribe`. Returns `Ok(true)` when this call
    /// attached the very first subscriber for `(kind, resource_id)`
    /// (i.e. the caller must spawn the debouncer). `sub_id` is the
    /// per-call subscriber id surfaced via `_meta.sub_id` on the
    /// legacy `resources/subscribe` path (Phase 2).
    ///
    /// Returns the spec'd cap errors when the configured ceilings are
    /// exhausted; capacity is checked atomically against the live
    /// `subscribers` snapshot before any state mutates so a refused
    /// subscribe leaves zero side effects.
    fn insert_subscriber(
        &self,
        kind: ResourceKind,
        resource_id: &str,
        uri: &str,
        peer: Arc<dyn PeerHandle>,
        sub_id: SubId,
    ) -> Result<(bool, SubscribeDisposition), DomainError> {
        let peer_id = peer.id();
        self.check_capacity(uri, &peer_id)?;
        let sub = Subscriber {
            peer_id: peer_id.clone(),
            sub_id: sub_id.clone(),
            peer,
            kind,
            resource_id: resource_id.to_string(),
        };
        let mut entry = self.subscribers.entry(uri.to_string()).or_default();
        // The pair's prior presence is known under the same shard guard
        // that replaces it; no second lookup and no lock are needed.
        let existed = entry.iter().any(|s| s.peer_id == peer_id);
        // Replace any prior subscription from the same peer on this URI.
        entry.retain(|s| s.peer_id != peer_id);
        entry.push(sub);
        let first = entry.len() == 1;
        drop(entry);
        let disposition = if existed {
            SubscribeDisposition::Refreshed
        } else {
            SubscribeDisposition::Created
        };

        // Make sure the (peer, uri) and (sub_id, uri) cursors exist
        // before any read happens. The two paths share `PeerProgress`
        // shape so v4 callers and v5 lane callers see consistent
        // semantics.
        self.peer_progress
            .entry((peer_id, uri.to_string()))
            .or_insert_with(|| Arc::new(PeerProgress::default()));
        self.sub_progress
            .entry((sub_id, uri.to_string()))
            .or_insert_with(|| Arc::new(PeerProgress::default()));
        Ok((first, disposition))
    }
}

impl<N> ProducerForwarder for MemoryRegistry<N>
where
    N: NotifierPort + Send + Sync + 'static,
{
    fn forward_poke(&self, kind: ResourceKind, id: &str) {
        // Mirror legacy producer pokes into the hexagonal debouncer
        // so `sub_open` lanes wake up alongside legacy peer subs.
        self.poke(kind, id);
    }

    fn forward_record_bytes(&self, kind: ResourceKind, id: &str, bytes_added: usize) {
        // Record bytes on the hexagonal counter. The hexagonal
        // debouncer will swap + emit through the lane bridge on the
        // next flush, attributing the byte delta to lane `bytes_sent`.
        self.record_bytes(kind, id, bytes_added);
    }

    fn forward_tail_bytes(&self, kind: ResourceKind, id: &str, bytes_added: &[u8]) {
        // ADR 0012 phase 9 — forward through the byte-tail aware
        // entry point so the production registry drives both the
        // debouncer cadence and the inline-push lane fan-out.
        self.record_tail_bytes(kind, id, bytes_added);
    }

    fn forward_truncation(&self, uri: &str, bytes_dropped: u64) {
        self.compensate_truncation(uri, bytes_dropped);
    }

    fn forward_resource_end(&self, kind: ResourceKind, id: &str) {
        self.end_resource(kind, id);
    }

    fn forward_lane_gc(&self) -> usize {
        let dropped = self.sweep_peers();
        // Closing the lanes through the close sink releases a debouncer
        // only when no live consumer remains, so a live peer sharing the
        // URI is untouched and its sequence/tail state survives.
        let closed_lanes = self
            .lane_bridge
            .load_full()
            .as_ref()
            .as_ref()
            .map_or(0, |bridge| bridge.gc_closed_lanes().len());
        dropped.saturating_add(closed_lanes)
    }
}

impl<N> DebouncerActivator for MemoryRegistry<N>
where
    N: NotifierPort + Send + Sync + 'static,
{
    fn ensure_for_uri(&self, uri: &str) {
        // Best-effort URI parse via the local helper. Any malformed
        // URI is a no-op (producer side will never broadcast for it).
        if let Some((kind, id)) = parse_uri(uri) {
            self.ensure_debouncer(kind, &id);
        }
    }
}

impl<N> SubscriberRegistryPort for MemoryRegistry<N>
where
    N: NotifierPort + Send + Sync + 'static,
{
    fn next_seq(&self, kind: ResourceKind, resource_id: &str) -> u64 {
        let counter = self.sequence_counter(kind, resource_id);
        counter.fetch_add(1, Ordering::Relaxed) + 1
    }

    fn current_seq(&self, kind: ResourceKind, resource_id: &str) -> u64 {
        self.sequence_counters[kind.index()]
            .get(resource_id)
            .map_or(0, |entry| entry.load(Ordering::Relaxed))
    }

    fn poke(&self, kind: ResourceKind, resource_id: &str) {
        self.flush_state(kind, resource_id).mark_dirty();
        if let Some(entry) = self.wakers[kind.index()].get(resource_id) {
            entry.notify_one();
        }
    }

    fn record_bytes(&self, kind: ResourceKind, resource_id: &str, bytes_added: usize) {
        if bytes_added == 0 {
            return;
        }
        // Lazy-insert the gate — the producer may write bytes before any
        // subscriber registers (and therefore before `ensure_debouncer`
        // runs). Bytes accumulate regardless; the debouncer drains the
        // gate on its first flush.
        let state = self.flush_state(kind, resource_id);
        let prev = state.add(bytes_added);
        // Disabled by env (`SSH_NOTIFY_FLUSH_BYTES=0`): the dirty flag
        // still drives the waker or force-flush arm.
        if self.flush_bytes_threshold == 0 {
            return;
        }
        let new = prev.saturating_add(bytes_added);
        // First crosser wins — `notify_one` only wakes the debouncer
        // once even under contention.
        if prev < self.flush_bytes_threshold
            && new >= self.flush_bytes_threshold
            && let Some(notify) = self.flush_now[kind.index()].get(resource_id)
        {
            notify.notify_one();
        }
    }

    fn record_tail_bytes(&self, kind: ResourceKind, resource_id: &str, bytes_added: &[u8]) {
        // ADR 0012 phase 9 (B2 ordering fix) — drive inline-push
        // synchronously from the producer site. `notify_lanes_inline`
        // mints each opt-in lane's `seq`/`cursor` on THIS thread, in
        // producer-call order, before spawning the async send. That is
        // what guarantees two back-to-back writes to the same `uri`
        // reconstruct in order on the peer; the previous producer-site
        // `tokio::spawn` assigned seq/cursor at task-execution time and
        // could reverse the fragments under the multi-thread runtime.
        // `bytes_added` is passed by reference (no owned copy here); the
        // single unavoidable copy lands in the composed `InlinePayload`
        // the send task owns. Opt-out subscribers see byte-identical
        // traffic because the legacy fan-out still rides the
        // debouncer-driven [`LaneNotifierBridge::notify_lanes`] path.
        if !bytes_added.is_empty() {
            let bridge_arc = self.lane_bridge.load_full();
            // The gate comes before `format_uri`, so a resource with no
            // inline lane allocates nothing here.
            if let Some(bridge) = bridge_arc.as_ref()
                && bridge.has_inline_lanes()
            {
                let uri = format_uri(kind, resource_id);
                bridge.notify_lanes_inline(&uri, bytes_added);
            }
            // BUG #3 fix — `forward://` has no `OutputStreamPort` backing
            // its bytes (unlike shell/command), so a default `sub_open`
            // (inline_push unset) or legacy `resources/subscribe`
            // consumer would otherwise get woken with nothing new to
            // read. Accumulate the raw tail here so `read_forward` can
            // serve it back.
            if kind == ResourceKind::Forward {
                self.append_event_tail(resource_id, bytes_added);
            }
        }
        self.record_bytes(kind, resource_id, bytes_added.len());
    }

    fn tail_snapshot(&self, kind: ResourceKind, resource_id: &str) -> Bytes {
        self.event_tails[kind.index()]
            .get(resource_id)
            .map_or_else(Bytes::new, |entry| (*entry.value().load_full()).clone())
    }

    fn compensate_truncation(&self, uri: &str, bytes_dropped: u64) {
        if bytes_dropped == 0 {
            return;
        }
        for entry in &self.peer_progress {
            if entry.key().1 == uri {
                let progress = entry.value();
                let current = progress.byte_cursor.load(Ordering::Relaxed);
                let next = current.saturating_sub(bytes_dropped);
                progress.byte_cursor.store(next, Ordering::Relaxed);
            }
        }
        // Mirror the cursor compensation on the v5 (sub_id, uri)
        // index so per-`SubId` consumers stay in sync after a head
        // truncation in the resource ring buffer.
        for entry in &self.sub_progress {
            if entry.key().1 == uri {
                let progress = entry.value();
                let current = progress.byte_cursor.load(Ordering::Relaxed);
                let next = current.saturating_sub(bytes_dropped);
                progress.byte_cursor.store(next, Ordering::Relaxed);
            }
        }
    }

    fn snapshot_subscribers(&self, uri: &str) -> Vec<SubscriberSnapshot> {
        self.subscribers.get(uri).map_or_else(Vec::new, |entry| {
            entry
                .value()
                .iter()
                .map(|sub| SubscriberSnapshot {
                    peer_id: sub.peer_id.clone(),
                    uri: uri.to_string(),
                    kind: sub.kind,
                    resource_id: sub.resource_id.clone(),
                })
                .collect()
        })
    }

    fn peer_byte_cursor(&self, peer_id: &PeerId, uri: &str) -> u64 {
        self.peer_progress
            .get(&(peer_id.clone(), uri.to_string()))
            .map_or(0, |entry| entry.byte_cursor.load(Ordering::Relaxed))
    }

    fn advance_peer_cursor(&self, peer_id: &PeerId, uri: &str, target: u64) -> u64 {
        let progress = self.peer_progress(peer_id, uri);
        progress.byte_cursor.fetch_max(target, Ordering::Relaxed);
        progress.byte_cursor.load(Ordering::Relaxed)
    }

    fn sweep_peers(&self) -> usize {
        let mut closed: Vec<PeerId> = Vec::new();
        let mut seen: HashSet<PeerId> = HashSet::new();
        for entry in &self.subscribers {
            collect_closed_peer(entry.value(), &mut seen, &mut closed);
        }
        let dropped = closed.len();
        for peer_id in closed {
            self.drop_peer_sync(&peer_id);
        }
        dropped
    }
}

/// Append the not-yet-seen `peer_id`s in `subs` whose transport has
/// closed.
fn collect_closed_peer(subs: &[Subscriber], seen: &mut HashSet<PeerId>, closed: &mut Vec<PeerId>) {
    for sub in subs {
        if seen.insert(sub.peer_id.clone()) && sub.peer.is_closed() {
            closed.push(sub.peer_id.clone());
        }
    }
}

impl<N> SubscriberRegistryAsync for MemoryRegistry<N>
where
    N: NotifierPort + Send + Sync + 'static,
{
    async fn subscribe(
        &self,
        kind: ResourceKind,
        resource_id: String,
        uri: String,
        peer: Arc<dyn PeerHandle>,
    ) -> Result<SubscribeDisposition, DomainError> {
        // v4-compat path: synthesise a fresh UUIDv7 sub_id so the
        // (sub_id, uri) cursor index is populated alongside the v4
        // (peer_id, uri) cursor. Hosts that consume the new
        // `_meta.sub_id` channel get a stable handle; legacy hosts
        // that ignore it observe identical v4 behaviour.
        let sub_id = SubId::new(Uuid::now_v7().to_string());
        let (first, disposition) =
            self.insert_subscriber(kind, &resource_id, &uri, peer, sub_id)?;
        if first {
            // First subscriber for this resource — spawn the debouncer.
            // The task itself runs against an `Arc<Self>` upgraded from
            // the cyclic back-reference, so `&self` is enough here.
            self.ensure_debouncer(kind, &resource_id);
        }
        Ok(disposition)
    }

    async fn unsubscribe(&self, peer_id: &PeerId, uri: &str) -> bool {
        self.unsubscribe_sync(peer_id, uri)
    }

    async fn drop_peer(&self, peer_id: &PeerId) {
        self.drop_peer_sync(peer_id);
    }
}

/// Format a URI for `(kind, id)`. Mirrors the v3 helper of the same name.
#[must_use]
pub fn format_uri(kind: ResourceKind, id: &str) -> String {
    let scheme = match kind {
        ResourceKind::Shell => "shell",
        ResourceKind::Command => "command",
        ResourceKind::Transfer => "transfer",
        ResourceKind::Session => "session",
        ResourceKind::Forward => "forward",
        ResourceKind::Serial => "serial",
        ResourceKind::Rsync => "rsync",
    };
    let suffix = match kind {
        ResourceKind::Shell | ResourceKind::Command | ResourceKind::Serial => "output",
        ResourceKind::Transfer | ResourceKind::Rsync => "progress",
        ResourceKind::Session => "health",
        ResourceKind::Forward => "events",
    };
    format!("{scheme}://{id}/{suffix}")
}

/// Parse `scheme://id/suffix` back into `(kind, id)`. Returns `None`
/// for unknown schemes.
#[must_use]
pub fn parse_uri(uri: &str) -> Option<(ResourceKind, String)> {
    let (scheme, rest) = uri.split_once("://")?;
    let kind = match scheme {
        "shell" => ResourceKind::Shell,
        "command" => ResourceKind::Command,
        "transfer" => ResourceKind::Transfer,
        "session" => ResourceKind::Session,
        "forward" => ResourceKind::Forward,
        "serial" => ResourceKind::Serial,
        "rsync" => ResourceKind::Rsync,
        unknown => {
            debug!("parse_uri: unknown scheme {unknown}");
            return None;
        }
    };
    let id = rest.split_once('/').map_or(rest, |(id, _)| id);
    Some((kind, id.to_string()))
}

/// Configuration consumed by the per-resource debouncer task.
#[derive(Debug, Clone, Copy)]
struct DebouncerConfig {
    debounce_ms: u64,
    force_flush_ms: u64,
    keepalive_s: u64,
    cooldown_ms: u64,
}

fn uris_for_peer(subs: &DashMap<String, Vec<Subscriber>>, peer_id: &PeerId) -> Vec<String> {
    subs.iter()
        .filter_map(|entry| {
            entry
                .value()
                .iter()
                .any(|s| &s.peer_id == peer_id)
                .then(|| entry.key().clone())
        })
        .collect()
}

/// Wakeup and pending-window handles of one debouncer task.
struct DebouncerChannels {
    waker: Arc<Notify>,
    flush_now: Arc<Notify>,
    state: Arc<FlushState>,
}

impl DebouncerChannels {
    /// Take the pending window, or `None` when the resource is clean.
    fn take(&self) -> Option<usize> {
        let (dirty, bytes) = self.state.take();
        (dirty || bytes > 0).then_some(bytes)
    }
}

/// Sleep out the remainder of `cooldown` since the previous broadcast and
/// stamp the new one. A `None` clock broadcasts at once.
async fn pace(last_broadcast: &mut Option<Instant>, cooldown: Duration) {
    if let Some(previous) = *last_broadcast {
        let elapsed = previous.elapsed();
        if elapsed < cooldown {
            time::sleep(cooldown.saturating_sub(elapsed)).await;
        }
    }
    *last_broadcast = Some(Instant::now());
}

/// Serve a threshold crossing: broadcast the window at once unless the
/// cooldown still runs, and fold in whatever arrived meanwhile.
async fn serve_flush_now<N>(
    registry: &Arc<MemoryRegistry<N>>,
    uri: &str,
    channels: &DebouncerChannels,
    last_broadcast: &mut Option<Instant>,
    cooldown: Duration,
) where
    N: NotifierPort + Send + Sync + 'static,
{
    let Some(bytes) = channels.take() else {
        return;
    };
    pace(last_broadcast, cooldown).await;
    let extra = channels.state.take().1;
    registry
        .byte_triggered_flushes
        .fetch_add(1, Ordering::Relaxed);
    broadcast(registry, uri, bytes.saturating_add(extra)).await;
}

/// Serve a producer wakeup after the debounce sleep; a crossing inside the
/// sleep shortens it and counts as a byte-triggered flush.
async fn serve_waker<N>(
    registry: &Arc<MemoryRegistry<N>>,
    uri: &str,
    channels: &DebouncerChannels,
    last_broadcast: &mut Option<Instant>,
    debounce: Duration,
    cooldown: Duration,
) where
    N: NotifierPort + Send + Sync + 'static,
{
    let sleep = time::sleep(debounce);
    tokio::pin!(sleep);
    let via_flush = tokio::select! {
        biased;
        () = channels.flush_now.notified() => true,
        () = &mut sleep => false,
    };
    let Some(bytes) = channels.take() else {
        return;
    };
    pace(last_broadcast, cooldown).await;
    let extra = channels.state.take().1;
    if via_flush {
        registry
            .byte_triggered_flushes
            .fetch_add(1, Ordering::Relaxed);
    }
    broadcast(registry, uri, bytes.saturating_add(extra)).await;
}

/// Serve the force-flush tick: silent on a clean resource.
async fn serve_force_flush<N>(
    registry: &Arc<MemoryRegistry<N>>,
    uri: &str,
    channels: &DebouncerChannels,
    last_broadcast: &mut Option<Instant>,
) where
    N: NotifierPort + Send + Sync + 'static,
{
    let Some(bytes) = channels.take() else {
        return;
    };
    broadcast(registry, uri, bytes).await;
    *last_broadcast = Some(Instant::now());
}

/// Serve the keepalive tick: always broadcast, pending window or not.
async fn serve_keepalive<N>(
    registry: &Arc<MemoryRegistry<N>>,
    uri: &str,
    channels: &DebouncerChannels,
    last_broadcast: &mut Option<Instant>,
) where
    N: NotifierPort + Send + Sync + 'static,
{
    let (_, bytes) = channels.state.take();
    debug!("keepalive broadcast uri={uri} bytes={bytes}");
    broadcast(registry, uri, bytes).await;
    *last_broadcast = Some(Instant::now());
}

/// Build the force-flush and keepalive tickers with their first tick drained.
async fn debouncer_ticks(cfg: DebouncerConfig) -> (Interval, Interval) {
    let mut keepalive_tick = interval(Duration::from_secs(cfg.keepalive_s));
    keepalive_tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    keepalive_tick.tick().await; // drain immediate first tick
    let mut force_flush_tick = interval(Duration::from_millis(cfg.force_flush_ms));
    force_flush_tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    force_flush_tick.tick().await;
    (force_flush_tick, keepalive_tick)
}

async fn debouncer_task<N>(
    registry: Arc<MemoryRegistry<N>>,
    uri: String,
    channels: DebouncerChannels,
    cfg: DebouncerConfig,
) where
    N: NotifierPort + Send + Sync + 'static,
{
    let (force_flush_tick, keepalive_tick) = debouncer_ticks(cfg).await;
    run_debouncer(
        &registry,
        &uri,
        &channels,
        force_flush_tick,
        keepalive_tick,
        Duration::from_millis(cfg.debounce_ms),
        Duration::from_millis(cfg.cooldown_ms),
    )
    .await;
}

async fn run_debouncer<N>(
    registry: &Arc<MemoryRegistry<N>>,
    uri: &str,
    channels: &DebouncerChannels,
    mut force_flush_tick: Interval,
    mut keepalive_tick: Interval,
    debounce: Duration,
    cooldown: Duration,
) where
    N: NotifierPort + Send + Sync + 'static,
{
    let mut last_broadcast: Option<Instant> = None;
    loop {
        tokio::select! {
            biased;
            () = channels.flush_now.notified() => {
                serve_flush_now(registry, uri, channels, &mut last_broadcast, cooldown).await;
            }
            () = channels.waker.notified() => {
                serve_waker(registry, uri, channels, &mut last_broadcast, debounce, cooldown)
                    .await;
            }
            _ = force_flush_tick.tick() => {
                serve_force_flush(registry, uri, channels, &mut last_broadcast).await;
            }
            _ = keepalive_tick.tick() => {
                serve_keepalive(registry, uri, channels, &mut last_broadcast).await;
            }
        }
    }
}

async fn broadcast<N>(registry: &Arc<MemoryRegistry<N>>, uri: &str, bytes_added: usize)
where
    N: NotifierPort + Send + Sync + 'static,
{
    // Phase 4-equivalent fanout for stdio/HTTP transports: also
    // notify every `sub_open`-created lane bound to this URI
    // through the installed [`LaneNotifierBridge`]. The bridge runs
    // BEFORE the legacy peer fanout so lane stats stay in lock-step
    // even when the legacy subscriber set is empty.
    let bridge_arc = registry.lane_bridge.load_full();
    if let Some(bridge) = bridge_arc.as_ref() {
        bridge.notify_lanes(uri, bytes_added).await;
    }
    // Snapshot subscribers BEFORE awaiting so we never hold a DashMap
    // shard guard across `.await`.
    let subs: Vec<Arc<dyn PeerHandle>> = registry
        .subscribers
        .get(uri)
        .map(|entry| entry.value().iter().map(|s| Arc::clone(&s.peer)).collect())
        .unwrap_or_default();
    if subs.is_empty() {
        return;
    }
    for peer in subs {
        let peer_id = peer.id();
        if let Err(err) = registry.notifier.notify_resource_updated(peer, uri).await {
            debug!("notify_resource_updated failed for peer {peer_id}: {err}");
        }
    }
}

#[allow(
    clippy::unwrap_used,
    reason = "tests use unwrap for brevity per AGENTS.md test policy"
)]
#[allow(
    unsafe_code,
    reason = "Rust 2024 requires unsafe for env::set_var; tests serialize via ENV_TEST_MUTEX"
)]
#[cfg(test)]
mod tests {
    use super::format_uri;
    use super::*;
    use crate::adapters::id_generator::uuid::UuidIds;
    use crate::adapters::subscription::lane_bridge::LaneFanoutBridge;
    use crate::adapters::subscription::lane_bridge::install_lane_lifetime;
    use crate::adapters::subscription::memory_registry::MemoryRegistry;
    use crate::adapters::subscription::memory_registry::ResourceKind;
    use crate::domain::inline_payload::InlinePayload;
    use crate::ports::lane_admin::LaneAdmin;

    use crate::adapters::subscription::subscriber_lane::SubscriberLaneAdapter;
    use crate::domain::error::DomainError;
    use crate::domain::filter_rule::FilterRule;
    use crate::domain::lag_policy::LagPolicy;
    use crate::domain::peer_id::PeerId;
    use crate::domain::subscription_lifetime::SubscriptionLifetime;
    use crate::ports::lane_policy::LanePolicy;
    use crate::ports::local_subscriber_lane_async::SubscriberLaneAsync;
    use crate::ports::notifier::DebouncerActivator;
    use crate::ports::notifier::NotifierPort;
    use crate::ports::notifier::PeerHandle;
    use crate::ports::subscriber_registry::SubscriberRegistryPort;
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    /// Test notifier that records every `(peer_id, uri)` pair it sees.
    /// ADR 0012 phase 2 extends the fake with a parallel inline-output
    /// recorder so later phases can assert on the inline-push lane.
    #[derive(Debug, Default)]
    struct RecordingNotifier {
        events: Mutex<Vec<(PeerId, String)>>,
        inline_events: Mutex<Vec<(PeerId, crate::domain::inline_payload::InlinePayload)>>,
    }

    impl NotifierPort for RecordingNotifier {
        async fn notify_resource_updated(
            &self,
            peer: Arc<dyn PeerHandle>,
            uri: &str,
        ) -> Result<(), DomainError> {
            self.events
                .lock()
                .unwrap()
                .push((peer.id(), uri.to_string()));
            Ok(())
        }

        async fn notify_ssh_output(
            &self,
            peer: Arc<dyn PeerHandle>,
            payload: crate::domain::inline_payload::InlinePayload,
        ) -> Result<(), DomainError> {
            self.inline_events
                .lock()
                .unwrap()
                .push((peer.id(), payload));
            Ok(())
        }
    }

    fn _assert_notifier<T: NotifierPort + Send + Sync + 'static>() {}

    /// Stub peer with toggleable `is_closed` state.
    #[derive(Debug)]
    struct StubPeer {
        id: PeerId,
        closed: std::sync::atomic::AtomicBool,
    }

    impl StubPeer {
        fn new(id: &str) -> Arc<Self> {
            Arc::new(Self {
                id: PeerId::new(id.to_string()),
                closed: std::sync::atomic::AtomicBool::new(false),
            })
        }
        fn close(&self) {
            self.closed.store(true, Ordering::Relaxed);
        }
    }

    impl PeerHandle for StubPeer {
        fn id(&self) -> PeerId {
            self.id.clone()
        }
        fn is_closed(&self) -> bool {
            self.closed.load(Ordering::Relaxed)
        }
    }

    fn registry() -> Arc<MemoryRegistry<RecordingNotifier>> {
        let notifier = Arc::new(RecordingNotifier::default());
        MemoryRegistry::new(notifier)
    }

    fn total_entries<V>(maps: &[dashmap::DashMap<String, V>]) -> usize {
        maps.iter().map(dashmap::DashMap::len).sum()
    }

    fn all_empty<V>(maps: &[dashmap::DashMap<String, V>]) -> bool {
        maps.iter().all(dashmap::DashMap::is_empty)
    }

    #[tokio::test]
    async fn notify_ssh_output_records_payload() {
        // Phase 2 (ADR 0012) regression: the fake notifier must record
        // every inline-push payload it receives so later phases can
        // assert on the inline-push lane against this very fixture.

        let notifier = Arc::new(RecordingNotifier::default());
        let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-inline");
        let payload = InlinePayload::new(
            SubId::new("0193f04e-3a2b-7c12-8d11-1f1f04ab92e1".to_string()),
            "shell://peer-inline/output".to_string(),
            3,
            42,
            b"world".to_vec(),
            false,
        );
        notifier
            .notify_ssh_output(Arc::clone(&peer), payload.clone())
            .await
            .unwrap();
        let recorded = notifier.inline_events.lock().unwrap();
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0].0, peer.id());
        assert_eq!(recorded[0].1, payload);
    }

    #[test]
    fn next_seq_increments_monotonically() {
        let reg = registry();
        let a = reg.next_seq(ResourceKind::Shell, "shell-1");
        let b = reg.next_seq(ResourceKind::Shell, "shell-1");
        let c = reg.next_seq(ResourceKind::Shell, "shell-1");
        assert_eq!(a, 1);
        assert_eq!(b, 2);
        assert_eq!(c, 3);
        assert_eq!(reg.current_seq(ResourceKind::Shell, "shell-1"), 3);
    }

    #[test]
    fn next_seq_per_kind_independent() {
        let reg = registry();
        assert_eq!(reg.next_seq(ResourceKind::Shell, "id"), 1);
        assert_eq!(reg.next_seq(ResourceKind::Command, "id"), 1);
        assert_eq!(reg.next_seq(ResourceKind::Transfer, "id"), 1);
        assert_eq!(reg.next_seq(ResourceKind::Session, "id"), 1);
        assert_eq!(reg.next_seq(ResourceKind::Forward, "id"), 1);
    }

    #[test]
    fn current_seq_zero_when_never_allocated() {
        let reg = registry();
        assert_eq!(reg.current_seq(ResourceKind::Transfer, "x"), 0);
    }

    #[test]
    fn poke_without_subscribers_is_noop() {
        let reg = registry();
        reg.poke(ResourceKind::Shell, "missing");
    }

    #[test]
    fn record_bytes_without_debouncer_is_noop() {
        let reg = registry();
        // No debouncer attached for this resource yet.
        reg.record_bytes(ResourceKind::Command, "ghost", 65_536);
        assert_eq!(reg.byte_flush_total(), 0);
    }

    #[tokio::test]
    async fn record_bytes_does_not_fire_below_threshold() {
        // Default threshold is 64 KiB; sub-threshold writes must NOT
        // increment the byte-triggered counter.
        let reg = registry();
        let _outcome = reg
            .subscribe(
                ResourceKind::Command,
                "cmd-sub-threshold".to_string(),
                "command://cmd-sub-threshold/output".to_string(),
                StubPeer::new("peer-a") as Arc<dyn PeerHandle>,
            )
            .await;
        assert!(_outcome.is_ok(), "subscribe must succeed");
        // Walk close to the threshold but stop short.
        for _ in 0..7 {
            reg.record_bytes(ResourceKind::Command, "cmd-sub-threshold", 8 * 1024);
        }
        // 56 KiB < 64 KiB → no byte-triggered flush.
        assert_eq!(reg.byte_flush_total(), 0);
    }

    #[tokio::test]
    async fn record_bytes_fires_at_threshold_boundary() {
        let reg = registry();
        let _outcome = reg
            .subscribe(
                ResourceKind::Command,
                "cmd-flush".to_string(),
                "command://cmd-flush/output".to_string(),
                StubPeer::new("peer-b") as Arc<dyn PeerHandle>,
            )
            .await;
        assert!(_outcome.is_ok(), "subscribe must succeed");
        // First chunk: still under the threshold.
        reg.record_bytes(ResourceKind::Command, "cmd-flush", 60 * 1024);
        // Second chunk crosses 64 KiB → exactly one byte-triggered
        // flush must fire (counted by the debouncer task).
        reg.record_bytes(ResourceKind::Command, "cmd-flush", 8 * 1024);
        // Yield so the debouncer task observes the notify_one.
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        assert!(
            reg.byte_flush_total() >= 1,
            "byte-triggered flush should have fired (got {})",
            reg.byte_flush_total()
        );
    }

    #[test]
    fn flush_bytes_threshold_getter_reports_default() {
        let reg = registry();
        // The default registry resolves the env var at construction.
        // With no env override the value must equal the documented
        // default (64 KiB) or be `0` if a previous test left the env
        // set — guard against env leakage by only asserting >= floor.
        let value = reg.flush_bytes_threshold();
        assert!(
            value == 0 || value >= 1_024,
            "threshold must be 0 (disabled) or >= 1024 (clamped); got {value}"
        );
    }

    #[test]
    fn compensate_truncation_decrements_matching_uri_only() {
        let reg = registry();
        let p1 = reg.peer_progress(&PeerId::new("peer-1".to_string()), "shell://a/output");
        let p2 = reg.peer_progress(&PeerId::new("peer-2".to_string()), "shell://a/output");
        let other = reg.peer_progress(&PeerId::new("peer-1".to_string()), "shell://b/output");
        p1.byte_cursor.store(100, Ordering::Relaxed);
        p2.byte_cursor.store(50, Ordering::Relaxed);
        other.byte_cursor.store(77, Ordering::Relaxed);

        reg.compensate_truncation("shell://a/output", 30);

        assert_eq!(p1.byte_cursor.load(Ordering::Relaxed), 70);
        assert_eq!(p2.byte_cursor.load(Ordering::Relaxed), 20);
        assert_eq!(other.byte_cursor.load(Ordering::Relaxed), 77);
    }

    #[test]
    fn compensate_truncation_saturates_at_zero() {
        let reg = registry();
        let p = reg.peer_progress(&PeerId::new("p".to_string()), "shell://a/output");
        p.byte_cursor.store(10, Ordering::Relaxed);
        reg.compensate_truncation("shell://a/output", 100);
        assert_eq!(p.byte_cursor.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn compensate_truncation_zero_dropped_is_noop() {
        let reg = registry();
        let p = reg.peer_progress(&PeerId::new("p".to_string()), "shell://a/output");
        p.byte_cursor.store(10, Ordering::Relaxed);
        reg.compensate_truncation("shell://a/output", 0);
        assert_eq!(p.byte_cursor.load(Ordering::Relaxed), 10);
    }

    #[test]
    fn snapshot_subscribers_empty_for_unknown_uri() {
        let reg = registry();
        assert!(reg.snapshot_subscribers("shell://nope/output").is_empty());
    }

    #[tokio::test(flavor = "current_thread")]
    async fn subscribe_then_snapshot_returns_record() {
        let reg = registry();
        let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-A");
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "abc".to_string(),
            "shell://abc/output".to_string(),
            peer,
        )
        .await
        .unwrap();

        let snap = reg.snapshot_subscribers("shell://abc/output");
        assert_eq!(snap.len(), 1);
        assert_eq!(snap[0].peer_id.as_str(), "peer-A");
        assert_eq!(snap[0].kind, ResourceKind::Shell);
        assert_eq!(snap[0].resource_id, "abc");
    }

    #[tokio::test(flavor = "current_thread")]
    async fn unsubscribe_clears_snapshot_and_progress() {
        let reg = registry();
        let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-A");
        let peer_id = PeerId::new("peer-A".to_string());
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "abc".to_string(),
            "shell://abc/output".to_string(),
            peer,
        )
        .await
        .unwrap();
        let _progress = reg.peer_progress(&peer_id, "shell://abc/output");
        SubscriberRegistryAsync::unsubscribe(reg.as_ref(), &peer_id, "shell://abc/output").await;
        assert!(reg.snapshot_subscribers("shell://abc/output").is_empty());
    }

    /// Regression guard for the idempotent-unsubscribe lifecycle bug
    /// (v7.0.1 backlog). The first unsubscribe must return `true`;
    /// the second must return `false` — so callers can avoid calling
    /// `LifecyclePolicyPort::on_unsubscribe` twice, which would
    /// underflow `sub_count` and return `DomainError::Internal`.
    #[tokio::test(flavor = "current_thread")]
    async fn unsubscribe_idempotent_returns_false_on_second_call() {
        let reg = registry();
        let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-A");
        let peer_id = PeerId::new("peer-A".to_string());
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "abc".to_string(),
            "shell://abc/output".to_string(),
            peer,
        )
        .await
        .unwrap();

        // First unsubscribe: peer was registered — must return true.
        let first =
            SubscriberRegistryAsync::unsubscribe(reg.as_ref(), &peer_id, "shell://abc/output")
                .await;
        assert!(
            first,
            "first unsubscribe must return true (peer was present)"
        );

        // Second unsubscribe: already removed — must return false, not panic,
        // and not indicate a removal to lifecycle callers.
        let second =
            SubscriberRegistryAsync::unsubscribe(reg.as_ref(), &peer_id, "shell://abc/output")
                .await;
        assert!(
            !second,
            "second unsubscribe must return false (peer already gone — idempotent no-op)"
        );

        // And a completely unknown peer must also return false.
        let ghost_id = PeerId::new("peer-ghost".to_string());
        let ghost =
            SubscriberRegistryAsync::unsubscribe(reg.as_ref(), &ghost_id, "shell://abc/output")
                .await;
        assert!(
            !ghost,
            "unsubscribe for unknown peer must return false (idempotent no-op)"
        );
    }

    #[tokio::test(flavor = "current_thread")]
    async fn drop_peer_clears_all_uris() {
        let reg = registry();
        let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-A");
        let peer_id = PeerId::new("peer-A".to_string());
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "a".to_string(),
            "shell://a/output".to_string(),
            Arc::clone(&peer),
        )
        .await
        .unwrap();
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Command,
            "b".to_string(),
            "command://b/output".to_string(),
            peer,
        )
        .await
        .unwrap();

        SubscriberRegistryAsync::drop_peer(reg.as_ref(), &peer_id).await;

        assert!(reg.snapshot_subscribers("shell://a/output").is_empty());
        assert!(reg.snapshot_subscribers("command://b/output").is_empty());
    }

    #[tokio::test(flavor = "current_thread")]
    async fn sweep_peers_drops_only_closed_handles() {
        let reg = registry();
        let alive = StubPeer::new("alive");
        let dead = StubPeer::new("dead");
        let alive_handle: Arc<dyn PeerHandle> = Arc::clone(&alive) as Arc<dyn PeerHandle>;
        let dead_handle: Arc<dyn PeerHandle> = Arc::clone(&dead) as Arc<dyn PeerHandle>;
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "a".to_string(),
            "shell://a/output".to_string(),
            alive_handle,
        )
        .await
        .unwrap();
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "a".to_string(),
            "shell://a/output".to_string(),
            dead_handle,
        )
        .await
        .unwrap();

        dead.close();
        let dropped = reg.sweep_peers();
        assert_eq!(dropped, 1);
        let snap = reg.snapshot_subscribers("shell://a/output");
        assert_eq!(snap.len(), 1);
        assert_eq!(snap[0].peer_id.as_str(), "alive");
    }

    #[test]
    fn format_uri_round_trip() {
        for kind in [
            ResourceKind::Shell,
            ResourceKind::Command,
            ResourceKind::Transfer,
            ResourceKind::Session,
            ResourceKind::Forward,
        ] {
            let uri = format_uri(kind, "abc");
            let (parsed_kind, parsed_id) = parse_uri(&uri).unwrap();
            assert_eq!(parsed_kind, kind);
            assert_eq!(parsed_id, "abc");
        }
    }

    #[test]
    fn parse_uri_rejects_unknown_scheme() {
        assert!(parse_uri("foo://x/output").is_none());
        assert!(parse_uri("shell-no-scheme").is_none());
    }

    // --- v5 Phase 2 SubId-keyed cursor tests ----------------------

    #[tokio::test(flavor = "current_thread")]
    async fn subscribe_synthesises_sub_id_for_legacy_path() {
        let reg = registry();
        let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-A");
        let peer_id = PeerId::new("peer-A".to_string());
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "abc".to_string(),
            "shell://abc/output".to_string(),
            peer,
        )
        .await
        .unwrap();
        // The legacy subscribe path mints a SubId and indexes it on
        // the `(sub_id, uri)` cursor map — verifiable via the new
        // `sub_id_for` helper.
        let sub_id = reg
            .sub_id_for(&peer_id, "shell://abc/output")
            .expect("sub_id must be synthesised on legacy path");
        assert!(!sub_id.as_str().is_empty());
    }

    #[tokio::test(flavor = "current_thread")]
    async fn subscribe_known_id_uses_caller_supplied_id() {
        let reg = registry();
        let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-A");
        let supplied = SubId::new("019028a3-1111".to_string());
        let returned = reg
            .subscribe_known_id(
                ResourceKind::Shell,
                "abc",
                "shell://abc/output",
                peer,
                supplied.clone(),
            )
            .unwrap();
        assert_eq!(returned, supplied);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn sub_byte_cursor_is_zero_before_advance() {
        let reg = registry();
        let cursor = reg.sub_byte_cursor(&SubId::new("ghost".to_string()), "shell://x/output");
        assert_eq!(cursor, 0);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn advance_sub_cursor_is_atomic_max() {
        let reg = registry();
        let sub_id = SubId::new("s1".to_string());
        let v = reg.advance_sub_cursor(&sub_id, "shell://x/output", 100);
        assert_eq!(v, 100);
        let v = reg.advance_sub_cursor(&sub_id, "shell://x/output", 50);
        assert_eq!(v, 100); // monotonic — fetch_max keeps the higher value
        let v = reg.advance_sub_cursor(&sub_id, "shell://x/output", 250);
        assert_eq!(v, 250);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn compensate_truncation_decrements_sub_progress_index() {
        let reg = registry();
        let sub_id = SubId::new("s1".to_string());
        let _ = reg.advance_sub_cursor(&sub_id, "shell://x/output", 100);
        reg.compensate_truncation("shell://x/output", 30);
        assert_eq!(reg.sub_byte_cursor(&sub_id, "shell://x/output"), 70);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn compensate_truncation_saturates_sub_cursor_at_zero() {
        let reg = registry();
        let sub_id = SubId::new("s1".to_string());
        let _ = reg.advance_sub_cursor(&sub_id, "shell://x/output", 10);
        reg.compensate_truncation("shell://x/output", 1_000);
        assert_eq!(reg.sub_byte_cursor(&sub_id, "shell://x/output"), 0);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn unsubscribe_clears_sub_progress() {
        let reg = registry();
        let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-A");
        let peer_id = PeerId::new("peer-A".to_string());
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "abc".to_string(),
            "shell://abc/output".to_string(),
            peer,
        )
        .await
        .unwrap();
        let sub_id = reg
            .sub_id_for(&peer_id, "shell://abc/output")
            .expect("synthesised sub_id");
        let _ = reg.advance_sub_cursor(&sub_id, "shell://abc/output", 50);
        SubscriberRegistryAsync::unsubscribe(reg.as_ref(), &peer_id, "shell://abc/output").await;
        // After unsubscribe the (sub_id, uri) cursor is gone — a
        // fresh read returns the default 0 (the entry is no longer
        // tracked).
        assert_eq!(reg.sub_byte_cursor(&sub_id, "shell://abc/output"), 0);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn sub_id_for_returns_none_when_no_subscription() {
        let reg = registry();
        let peer_id = PeerId::new("ghost".to_string());
        assert!(reg.sub_id_for(&peer_id, "shell://x/output").is_none());
    }

    #[tokio::test(flavor = "current_thread")]
    async fn legacy_subscribe_keeps_v4_peer_cursor_path_working() {
        let reg = registry();
        let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-A");
        let peer_id = PeerId::new("peer-A".to_string());
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "abc".to_string(),
            "shell://abc/output".to_string(),
            peer,
        )
        .await
        .unwrap();
        // v4 host that ignores _meta.sub_id keeps using the
        // (peer_id, uri) cursor — exact same shape as v4.
        let v = reg.advance_peer_cursor(&peer_id, "shell://abc/output", 64);
        assert_eq!(v, 64);
        assert_eq!(reg.peer_byte_cursor(&peer_id, "shell://abc/output"), 64);
    }

    // ---- v5 SSH_MAX_SUBS_PER_URI / SSH_MAX_SUBS_TOTAL caps -----------

    fn capped_registry(max_per_uri: u16, max_total: u16) -> Arc<MemoryRegistry<RecordingNotifier>> {
        let notifier = Arc::new(RecordingNotifier::default());
        MemoryRegistry::with_caps(notifier, max_per_uri, max_total)
    }

    #[tokio::test(flavor = "current_thread")]
    async fn subscribe_succeeds_at_per_uri_cap() {
        let reg = capped_registry(2, 32);
        let uri = "shell://capped/output";
        let p1: Arc<dyn PeerHandle> = StubPeer::new("p-1");
        let p2: Arc<dyn PeerHandle> = StubPeer::new("p-2");
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "capped".to_string(),
            uri.to_string(),
            p1,
        )
        .await
        .unwrap();
        // Second peer fills the cap exactly — must succeed.
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "capped".to_string(),
            uri.to_string(),
            p2,
        )
        .await
        .unwrap();
        assert_eq!(reg.subscribers_for_uri(uri), 2);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn subscribe_one_over_per_uri_cap_returns_typed_error() {
        let reg = capped_registry(2, 32);
        let uri = "shell://overflow/output";
        for i in 0..2 {
            let peer: Arc<dyn PeerHandle> = StubPeer::new(&format!("p-{i}"));
            SubscriberRegistryAsync::subscribe(
                reg.as_ref(),
                ResourceKind::Shell,
                "overflow".to_string(),
                uri.to_string(),
                peer,
            )
            .await
            .unwrap();
        }
        let extra: Arc<dyn PeerHandle> = StubPeer::new("p-extra");
        let err = SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "overflow".to_string(),
            uri.to_string(),
            extra,
        )
        .await
        .unwrap_err();
        match err {
            DomainError::MaxSubsPerUriExceeded { uri: u, limit } => {
                assert_eq!(u, uri);
                assert_eq!(limit, 2);
            }
            other => panic!("unexpected: {other:?}"),
        }
        // Refused subscribe must not have leaked any state into the
        // registry — the snapshot still shows exactly 2 subscribers.
        assert_eq!(reg.subscribers_for_uri(uri), 2);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn per_uri_cap_does_not_affect_other_uris() {
        let reg = capped_registry(1, 32);
        let p1: Arc<dyn PeerHandle> = StubPeer::new("p-1");
        let p2: Arc<dyn PeerHandle> = StubPeer::new("p-2");
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "a".to_string(),
            "shell://a/output".to_string(),
            p1,
        )
        .await
        .unwrap();
        // A different URI gets its own slot under the per-URI cap.
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "b".to_string(),
            "shell://b/output".to_string(),
            p2,
        )
        .await
        .unwrap();
        assert_eq!(reg.subscribers_for_uri("shell://a/output"), 1);
        assert_eq!(reg.subscribers_for_uri("shell://b/output"), 1);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn total_cap_blocks_subscribe_across_uris() {
        let reg = capped_registry(16, 1);
        let p1: Arc<dyn PeerHandle> = StubPeer::new("p-1");
        let p2: Arc<dyn PeerHandle> = StubPeer::new("p-2");
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "a".to_string(),
            "shell://a/output".to_string(),
            p1,
        )
        .await
        .unwrap();
        // Different URI — but the global cap is 1, so this fails.
        let err = SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "b".to_string(),
            "shell://b/output".to_string(),
            p2,
        )
        .await
        .unwrap_err();
        assert!(matches!(
            err,
            DomainError::MaxSubsTotalExceeded { limit: 1 }
        ));
    }

    #[tokio::test(flavor = "current_thread")]
    async fn unsubscribe_frees_slot_for_next_subscribe() {
        let reg = capped_registry(1, 32);
        let p1: Arc<dyn PeerHandle> = StubPeer::new("p-1");
        let p1_id = PeerId::new("p-1".to_string());
        let p2: Arc<dyn PeerHandle> = StubPeer::new("p-2");
        let uri = "shell://recycle/output";
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "recycle".to_string(),
            uri.to_string(),
            p1,
        )
        .await
        .unwrap();
        // Cap of 1 — second peer fails.
        let extra: Arc<dyn PeerHandle> = StubPeer::new("p-extra");
        let err = SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "recycle".to_string(),
            uri.to_string(),
            extra,
        )
        .await
        .unwrap_err();
        assert!(matches!(err, DomainError::MaxSubsPerUriExceeded { .. }));
        // Drop the first peer; second peer can now attach.
        SubscriberRegistryAsync::unsubscribe(reg.as_ref(), &p1_id, uri).await;
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "recycle".to_string(),
            uri.to_string(),
            p2,
        )
        .await
        .unwrap();
        assert_eq!(reg.subscribers_for_uri(uri), 1);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn re_subscribe_by_same_peer_does_not_consume_extra_slot() {
        // The legacy registry path replaces the live `Peer` handle on
        // re-subscribe — capacity check must mirror that and NOT
        // refuse a refresh from a peer that already has a slot.
        let reg = capped_registry(1, 32);
        let peer: Arc<dyn PeerHandle> = StubPeer::new("p-A");
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "x".to_string(),
            "shell://x/output".to_string(),
            Arc::clone(&peer),
        )
        .await
        .unwrap();
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "x".to_string(),
            "shell://x/output".to_string(),
            peer,
        )
        .await
        .unwrap();
        // Still exactly one slot — the refresh did not double-count.
        assert_eq!(reg.subscribers_for_uri("shell://x/output"), 1);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn with_caps_zero_clamps_to_one() {
        // A misconfigured env (cap = 0) clamps to 1 so subscribe still
        // works — the floor matches the lane adapter's behaviour.
        let reg = capped_registry(0, 0);
        let peer: Arc<dyn PeerHandle> = StubPeer::new("p-1");
        SubscriberRegistryAsync::subscribe(
            reg.as_ref(),
            ResourceKind::Shell,
            "x".to_string(),
            "shell://x/output".to_string(),
            peer,
        )
        .await
        .unwrap();
        assert_eq!(reg.subscribers_for_uri("shell://x/output"), 1);
    }

    fn adapter() -> Arc<SubscriberLaneAdapter<UuidIds>> {
        SubscriberLaneAdapter::new(Arc::new(UuidIds), 16, 16, 64)
    }

    fn policy(peer: Option<Arc<dyn PeerHandle>>) -> LanePolicy {
        LanePolicy {
            lag_policy: LagPolicy::Snapshot,
            lifetime: SubscriptionLifetime::Manual,
            filter: FilterRule::None,
            buffer_size: 16,
            peer,
        }
    }

    fn wired() -> (
        Arc<MemoryRegistry<RecordingNotifier>>,
        Arc<SubscriberLaneAdapter<UuidIds>>,
        Arc<RecordingNotifier>,
    ) {
        let notifier = Arc::new(RecordingNotifier::default());
        let reg = MemoryRegistry::new(Arc::clone(&notifier));
        let lanes = adapter();
        let bridge = LaneFanoutBridge::new(Arc::clone(&lanes), Arc::clone(&notifier));
        reg.install_lane_bridge(bridge);
        install_lane_lifetime(&reg, &lanes, |_| {});
        (reg, lanes, notifier)
    }

    async fn wait_events(notifier: &RecordingNotifier, wanted: usize) -> Vec<(PeerId, String)> {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
        loop {
            let seen = notifier.events.lock().unwrap().clone();
            if seen.len() >= wanted {
                return seen;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "timed out waiting for {wanted} event(s); saw {seen:?}"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Regression: the `record_tail_bytes` inline gate must read the live
    /// lane opt-in count, not the per-URI dispatch channel map. The map is
    /// only populated *after* the gate, so a channel-map predicate keeps
    /// the gate closed and `notifications/ssh/output` never fires.
    #[tokio::test(flavor = "multi_thread")]
    async fn record_tail_bytes_notifies_an_opted_in_inline_lane_once() {
        let (reg, lanes, notifier) = wired();
        let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-record-tail");
        let sub_id = lanes
            .open_lane(
                "shell://record-tail/output".into(),
                ResourceKind::Shell,
                "record-tail".into(),
                policy(Some(Arc::clone(&peer))),
            )
            .await
            .unwrap();
        assert!(lanes.inline_push(&sub_id, true));

        SubscriberRegistryPort::record_tail_bytes(
            reg.as_ref(),
            ResourceKind::Shell,
            "record-tail",
            b"hello",
        );

        let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
        loop {
            let seen = notifier.inline_events.lock().unwrap().len();
            if seen >= 1 {
                break;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "timed out waiting for notifications/ssh/output"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        // Let a would-be duplicate consumer deliver before asserting the
        // exact count: the gate must fire the inline path once per write.
        tokio::time::sleep(Duration::from_millis(100)).await;
        let events = notifier.inline_events.lock().unwrap();
        assert_eq!(events.len(), 1, "inline output must fire exactly once");
        assert_eq!(events[0].0, peer.id());
        assert_eq!(events[0].1.bytes, b"hello".to_vec());
    }

    #[test]
    fn ensure_without_a_presence_query_keeps_the_task_sync() {
        ensure_without_a_presence_query_keeps_the_task();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ensure_without_a_presence_query_keeps_the_task() {
        let reg = MemoryRegistry::new(Arc::new(RecordingNotifier::default()));
        DebouncerActivator::ensure_for_uri(reg.as_ref(), "shell://no-query/output");
        assert!(reg.has_debouncer(ResourceKind::Shell, "no-query"));
        reg.release_idle_uri("shell://no-query/output");
        assert!(reg.debounce_tasks.is_empty());
    }

    #[test]
    fn peer_unsubscribe_without_a_presence_query_stops_the_task_sync() {
        peer_unsubscribe_without_a_presence_query_stops_the_task();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn peer_unsubscribe_without_a_presence_query_stops_the_task() {
        let reg = MemoryRegistry::new(Arc::new(RecordingNotifier::default()));
        let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-no-query");
        let uri = "shell://no-query-peer/output";
        reg.subscribe_known_id(
            ResourceKind::Shell,
            "no-query-peer",
            uri,
            Arc::clone(&peer),
            SubId::new("legacy".into()),
        )
        .unwrap();
        DebouncerActivator::ensure_for_uri(reg.as_ref(), uri);
        assert!(SubscriberRegistryAsync::unsubscribe(reg.as_ref(), &peer.id(), uri).await);
        assert!(!reg.has_debouncer(ResourceKind::Shell, "no-query-peer"));
        assert!(reg.debounce_tasks.is_empty());
    }

    #[test]
    fn peer_unsubscribe_keeps_the_debouncer_a_lane_still_needs_sync() {
        peer_unsubscribe_keeps_the_debouncer_a_lane_still_needs();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn peer_unsubscribe_keeps_the_debouncer_a_lane_still_needs() {
        let (reg, lanes, notifier) = wired();
        let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-both");
        let uri = "shell://sh-d2/output".to_string();
        let lane_peer: Arc<dyn PeerHandle> = Arc::clone(&peer);
        lanes
            .open_lane(
                uri.clone(),
                ResourceKind::Shell,
                "sh-d2".into(),
                policy(Some(lane_peer)),
            )
            .await
            .unwrap();
        reg.subscribe_known_id(
            ResourceKind::Shell,
            "sh-d2",
            &uri,
            Arc::clone(&peer),
            SubId::new("legacy".into()),
        )
        .unwrap();
        DebouncerActivator::ensure_for_uri(reg.as_ref(), &uri);
        assert!(SubscriberRegistryAsync::unsubscribe(reg.as_ref(), &peer.id(), &uri).await);
        assert_eq!(lanes.list().len(), 1);
        assert!(reg.has_debouncer(ResourceKind::Shell, "sh-d2"));
        SubscriberRegistryPort::record_tail_bytes(reg.as_ref(), ResourceKind::Shell, "sh-d2", b"x");
        SubscriberRegistryPort::poke(reg.as_ref(), ResourceKind::Shell, "sh-d2");
        assert_eq!(wait_events(&notifier, 1).await[0].1, uri);
    }

    #[test]
    fn last_lane_close_stops_the_debouncer_sync() {
        last_lane_close_stops_the_debouncer();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn last_lane_close_stops_the_debouncer() {
        let (reg, lanes, _) = wired();
        let sub = lanes
            .open_lane(
                "shell://sh-last/output".into(),
                ResourceKind::Shell,
                "sh-last".into(),
                policy(None),
            )
            .await
            .unwrap();
        DebouncerActivator::ensure_for_uri(reg.as_ref(), "shell://sh-last/output");
        lanes.close_lane(&sub).await.unwrap();
        assert!(!reg.has_debouncer(ResourceKind::Shell, "sh-last"));
        assert!(reg.debounce_tasks.is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ensure_after_the_last_consumer_left_spawns_nothing() {
        let (reg, lanes, _) = wired();
        let sub = lanes
            .open_lane(
                "shell://sh-gone/output".into(),
                ResourceKind::Shell,
                "sh-gone".into(),
                policy(None),
            )
            .await
            .unwrap();
        // The close runs while the entry is still vacant, so it cannot stop
        // anything; the ensure that follows must decide before spawning and
        // leave nothing behind.
        lanes.close_lane(&sub).await.unwrap();
        let before = Arc::strong_count(&reg);
        DebouncerActivator::ensure_for_uri(reg.as_ref(), "shell://sh-gone/output");
        assert_eq!(
            Arc::strong_count(&reg),
            before,
            "no task may be spawned, so no strong handle is taken"
        );
        assert!(!reg.has_debouncer(ResourceKind::Shell, "sh-gone"));
        assert!(reg.debounce_tasks.is_empty());
        assert!(all_empty(&reg.wakers));
        assert!(all_empty(&reg.flush_now));
        assert!(all_empty(&reg.bytes_since_flush));
    }

    #[test]
    fn every_open_and_close_cycle_leaves_no_task_sync() {
        every_open_and_close_cycle_leaves_no_task();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn every_open_and_close_cycle_leaves_no_task() {
        let (reg, lanes, _) = wired();
        for i in 0..8_u8 {
            let id = format!("g-{i}");
            let uri = format!("shell://{id}/output");
            let sub = lanes
                .open_lane(uri.clone(), ResourceKind::Shell, id, policy(None))
                .await
                .unwrap();
            DebouncerActivator::ensure_for_uri(reg.as_ref(), &uri);
            lanes.close_lane(&sub).await.unwrap();
        }
        assert!(reg.debounce_tasks.is_empty());
    }

    #[test]
    fn last_peer_unsubscribe_without_a_lane_stops_the_debouncer_sync() {
        last_peer_unsubscribe_without_a_lane_stops_the_debouncer();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn last_peer_unsubscribe_without_a_lane_stops_the_debouncer() {
        let (reg, _, _) = wired();
        let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-only");
        let uri = "shell://peer-only/output";
        reg.subscribe_known_id(
            ResourceKind::Shell,
            "peer-only",
            uri,
            Arc::clone(&peer),
            SubId::new("legacy".into()),
        )
        .unwrap();
        DebouncerActivator::ensure_for_uri(reg.as_ref(), uri);
        assert!(SubscriberRegistryAsync::unsubscribe(reg.as_ref(), &peer.id(), uri).await);
        assert!(!reg.has_debouncer(ResourceKind::Shell, "peer-only"));
        assert!(reg.debounce_tasks.is_empty());
    }

    #[test]
    fn bytes_written_before_a_debouncer_exists_are_delivered_by_the_next_wakeup_sync() {
        bytes_written_before_a_debouncer_exists_are_delivered_by_the_next_wakeup();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn bytes_written_before_a_debouncer_exists_are_delivered_by_the_next_wakeup() {
        let (reg, lanes, notifier) = wired();
        let uri = "shell://pre/output";
        let threshold = reg.flush_bytes_threshold().max(1);
        SubscriberRegistryPort::record_tail_bytes(reg.as_ref(), ResourceKind::Shell, "pre", b"x");
        SubscriberRegistryPort::record_tail_bytes(
            reg.as_ref(),
            ResourceKind::Shell,
            "pre",
            &vec![b'y'; threshold],
        );
        lanes
            .open_lane(
                uri.into(),
                ResourceKind::Shell,
                "pre".into(),
                policy(Some(StubPeer::new("peer-pre"))),
            )
            .await
            .unwrap();
        DebouncerActivator::ensure_for_uri(reg.as_ref(), uri);
        SubscriberRegistryPort::poke(reg.as_ref(), ResourceKind::Shell, "pre");
        assert_eq!(wait_events(&notifier, 1).await[0].1, uri);
    }

    #[test]
    fn forward_tail_survives_without_a_task_sync() {
        forward_tail_survives_without_a_task();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn forward_tail_survives_without_a_task() {
        let reg = MemoryRegistry::new(Arc::new(RecordingNotifier::default()));
        SubscriberRegistryPort::record_tail_bytes(
            reg.as_ref(),
            ResourceKind::Forward,
            "f",
            b"tail-before-task",
        );
        let tail = SubscriberRegistryPort::tail_snapshot(reg.as_ref(), ResourceKind::Forward, "f");
        assert_eq!(&tail[..], b"tail-before-task");
        assert!(reg.debounce_tasks.is_empty());
    }

    #[test]
    fn registry_is_released_after_the_last_consumer_leaves_sync() {
        registry_is_released_after_the_last_consumer_leaves();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn registry_is_released_after_the_last_consumer_leaves() {
        let (reg, lanes, _) = wired();
        let sub = lanes
            .open_lane(
                "shell://released/output".into(),
                ResourceKind::Shell,
                "released".into(),
                policy(None),
            )
            .await
            .unwrap();
        DebouncerActivator::ensure_for_uri(reg.as_ref(), "shell://released/output");
        let weak = Arc::downgrade(&reg);
        drop(reg);
        lanes.close_lane(&sub).await.unwrap();
        drop(lanes);
        let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
        while weak.upgrade().is_some() {
            assert!(
                tokio::time::Instant::now() < deadline,
                "the registry must be released once the last consumer is gone"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    #[test]
    fn per_resource_maps_keep_the_sequence_and_tail_after_a_stop_sync() {
        per_resource_maps_keep_the_sequence_and_tail_after_a_stop();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn per_resource_maps_keep_the_sequence_and_tail_after_a_stop() {
        let (reg, lanes, _) = wired();
        for i in 0..8_u8 {
            let id = format!("g-{i}");
            let uri = format!("shell://{id}/output");
            let sub = lanes
                .open_lane(uri.clone(), ResourceKind::Shell, id.clone(), policy(None))
                .await
                .unwrap();
            DebouncerActivator::ensure_for_uri(reg.as_ref(), &uri);
            SubscriberRegistryPort::next_seq(reg.as_ref(), ResourceKind::Shell, &id);
            SubscriberRegistryPort::record_tail_bytes(
                reg.as_ref(),
                ResourceKind::Forward,
                &id,
                b"e",
            );
            lanes.close_lane(&sub).await.unwrap();
        }
        assert!(reg.debounce_tasks.is_empty());
        assert!(all_empty(&reg.wakers));
        assert!(all_empty(&reg.flush_now));
        assert_eq!(
            total_entries(&reg.bytes_since_flush),
            8,
            "the forward counter is a different key"
        );
        assert_eq!(
            total_entries(&reg.sequence_counters),
            8,
            "sequence counters are not the debouncer's"
        );
        assert_eq!(
            total_entries(&reg.event_tails),
            8,
            "event tails are not the debouncer's"
        );
    }

    fn assert_live_task(reg: &MemoryRegistry<RecordingNotifier>) {
        assert!(
            reg.debounce_tasks
                .contains_key(&(ResourceKind::Shell, "race".to_string()))
        );
        assert_eq!(reg.debounce_tasks.len(), 1);
        assert!(
            reg.wakers[ResourceKind::Shell.index()].contains_key("race"),
            "the waker entry must exist"
        );
        assert!(
            reg.flush_now[ResourceKind::Shell.index()].contains_key("race"),
            "the flush entry must exist"
        );
    }

    /// One wakeup must reach `peer` for the URI. The sample is taken before
    /// the write: the debouncer can deliver between the write and a later
    /// sample, and a sample taken afterwards would wait for an event that
    /// already arrived.
    async fn assert_one_delivery(
        reg: &MemoryRegistry<RecordingNotifier>,
        notifier: &RecordingNotifier,
        peer: &str,
    ) {
        let already = notifier.events.lock().unwrap().len();
        let flushes = reg.byte_flush_total();
        let payload = vec![b'x'; reg.flush_bytes_threshold().max(1)];
        SubscriberRegistryPort::record_tail_bytes(reg, ResourceKind::Shell, "race", &payload);
        // A force-flush or keepalive tick also notifies, so wait on both
        // facts that are asserted: the threshold write woke the debouncer and
        // an event from the expected peer reached the URI.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
        loop {
            let seen = notifier.events.lock().unwrap().clone();
            let delivered = seen
                .iter()
                .skip(already)
                .any(|(id, uri)| id.as_str() == peer && uri == "shell://race/output");
            if reg.byte_flush_total() > flushes && delivered {
                return;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "timed out waiting for a delivery to {peer}; saw {:?}",
                &seen[already.min(seen.len())..]
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    #[test]
    fn ensure_racing_stop_never_splits_the_task_from_its_waker_sync() {
        ensure_racing_stop_never_splits_the_task_from_its_waker();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ensure_racing_stop_never_splits_the_task_from_its_waker() {
        let (reg, lanes, notifier) = wired();
        let uri = "shell://race/output";
        for _ in 0..5_000_u16 {
            let lane = lanes
                .open_lane(uri.into(), ResourceKind::Shell, "race".into(), policy(None))
                .await
                .unwrap();
            DebouncerActivator::ensure_for_uri(reg.as_ref(), uri);
            let close_lanes = Arc::clone(&lanes);
            let close = tokio::spawn(async move {
                close_lanes.close_lane(&lane).await.unwrap();
            });
            let mut ensures = Vec::new();
            for _ in 0..32 {
                let ensure_reg = Arc::clone(&reg);
                ensures.push(tokio::spawn(async move {
                    DebouncerActivator::ensure_for_uri(ensure_reg.as_ref(), uri);
                }));
            }
            close.await.unwrap();
            for ensure in ensures {
                ensure.await.unwrap();
            }
            // Every round ends with the lane closed and every task joined,
            // so the only correct state is no task and no wakeup entry.
            let task = reg.debounce_tasks.len();
            let waker = total_entries(&reg.wakers);
            let flush = total_entries(&reg.flush_now);
            assert_eq!(task, 0, "no consumer left, so no task");
            assert_eq!(waker, 0, "no task, so no waker");
            assert_eq!(flush, 0, "no task, so no flush entry");
        }
        // A live consumer must end with all three entries present.
        let lane = lanes
            .open_lane(
                uri.into(),
                ResourceKind::Shell,
                "race".into(),
                policy(Some(StubPeer::new("peer-race"))),
            )
            .await
            .unwrap();
        DebouncerActivator::ensure_for_uri(reg.as_ref(), uri);
        assert_live_task(&reg);
        assert_one_delivery(&reg, &notifier, "peer-race").await;
        lanes.close_lane(&lane).await.unwrap();
    }

    #[test]
    fn a_stop_that_holds_the_entry_makes_the_opener_rebuild_every_map_sync() {
        a_stop_that_holds_the_entry_makes_the_opener_rebuild_every_map();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_stop_that_holds_the_entry_makes_the_opener_rebuild_every_map() {
        let notifier = Arc::new(RecordingNotifier::default());
        let reg = MemoryRegistry::new(Arc::clone(&notifier));
        let lanes = adapter();
        let bridge = LaneFanoutBridge::new(Arc::clone(&lanes), Arc::clone(&notifier));
        reg.install_lane_bridge(bridge);
        let lane = lanes
            .open_lane(
                "shell://race/output".into(),
                ResourceKind::Shell,
                "race".into(),
                policy(Some(StubPeer::new("peer-race"))),
            )
            .await
            .unwrap();
        reg.ensure_debouncer(ResourceKind::Shell, "race");
        let (evaluating_tx, evaluating_rx) = std::sync::mpsc::channel();
        let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
        let go_rx = std::sync::Mutex::new(go_rx);
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let calls_for_query = Arc::clone(&calls);
        // First answer: the lane is gone, so the stop removes. Second answer:
        // the opener is back, so the task the opener spawns stays.
        reg.install_lane_presence(Arc::new(move |_uri: &str| {
            if calls_for_query.fetch_add(1, Ordering::SeqCst) == 0 {
                evaluating_tx.send(()).unwrap();
                go_rx
                    .lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(2))
                    .unwrap();
                return false;
            }
            true
        }));
        let stop_reg = Arc::clone(&reg);
        let stopper = std::thread::spawn(move || stop_reg.release_idle_uri("shell://race/output"));
        // The stop now holds the entry shard and waits in the query.
        evaluating_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let ensure_reg = Arc::clone(&reg);
        let (opener_started_tx, opener_started_rx) = std::sync::mpsc::channel();
        let opener = tokio::spawn(async move {
            opener_started_tx.send(()).unwrap();
            DebouncerActivator::ensure_for_uri(ensure_reg.as_ref(), "shell://race/output");
        });
        // Let the opener task run and park on the entry shard the stop holds,
        // then release the stop: a stop that took the shard before evaluating
        // now removes the entries, and the opener rebuilds them.
        opener_started_rx
            .recv_timeout(Duration::from_secs(2))
            .unwrap();
        tokio::time::sleep(Duration::from_millis(10)).await;
        go_tx.send(()).unwrap();
        stopper.join().unwrap();
        opener.await.unwrap();
        // Whatever the stop removed, the opener rebuilt: the four entries
        // must be present together.
        assert_live_task(&reg);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_one_delivery(&reg, &notifier, "peer-race").await;
        lanes.close_lane(&lane).await.unwrap();
    }

    #[test]
    fn concurrent_ensure_spawns_one_task_sync() {
        concurrent_ensure_spawns_one_task();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn concurrent_ensure_spawns_one_task() {
        let (reg, lanes, _) = wired();
        let uri = "shell://race/output".to_string();
        let sub = lanes
            .open_lane(
                uri.clone(),
                ResourceKind::Shell,
                "race".into(),
                policy(None),
            )
            .await
            .unwrap();
        let before = Arc::strong_count(&reg);
        let barrier = Arc::new(tokio::sync::Barrier::new(32));
        let mut handles = Vec::new();
        for _ in 0..32 {
            let reg = Arc::clone(&reg);
            let barrier = Arc::clone(&barrier);
            let uri = uri.clone();
            handles.push(tokio::spawn(async move {
                barrier.wait().await;
                DebouncerActivator::ensure_for_uri(reg.as_ref(), &uri);
            }));
        }
        for handle in handles {
            handle.await.unwrap();
        }
        assert_eq!(Arc::strong_count(&reg) - before, 1);
        assert_live_task(&reg);
        lanes.close_lane(&sub).await.unwrap();
        assert!(reg.debounce_tasks.is_empty());
    }

    async fn one_round(
        reg: &Arc<MemoryRegistry<RecordingNotifier>>,
        lanes: &Arc<SubscriberLaneAdapter<UuidIds>>,
        notifier: &RecordingNotifier,
    ) {
        let uri = "shell://race/output";
        let l1 = lanes
            .open_lane(
                uri.into(),
                ResourceKind::Shell,
                "race".into(),
                policy(Some(StubPeer::new("peer-race"))),
            )
            .await
            .unwrap();
        DebouncerActivator::ensure_for_uri(reg.as_ref(), uri);
        let stop_lanes = Arc::clone(lanes);
        let stopper = tokio::spawn(async move {
            stop_lanes.close_lane(&l1).await.unwrap();
        });
        let open_reg = Arc::clone(reg);
        let open_lanes = Arc::clone(lanes);
        let opener = tokio::spawn(async move {
            let l2 = open_lanes
                .open_lane(
                    uri.into(),
                    ResourceKind::Shell,
                    "race".into(),
                    policy(Some(StubPeer::new("peer-race-2"))),
                )
                .await
                .unwrap();
            DebouncerActivator::ensure_for_uri(open_reg.as_ref(), uri);
            l2
        });
        stopper.await.unwrap();
        let l2 = opener.await.unwrap();
        assert_live_task(reg);
        assert_one_delivery(reg, notifier, "peer-race-2").await;
        lanes.close_lane(&l2).await.unwrap();
        assert!(reg.debounce_tasks.is_empty());
    }

    #[test]
    fn open_racing_last_lane_close_keeps_one_debouncer_sync() {
        open_racing_last_lane_close_keeps_one_debouncer();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn open_racing_last_lane_close_keeps_one_debouncer() {
        let (reg, lanes, notifier) = wired();
        for _ in 0..200_u16 {
            one_round(&reg, &lanes, &notifier).await;
        }
        assert!(reg.debounce_tasks.is_empty());
    }

    #[test]
    fn resources_subscribe_racing_last_lane_close_keeps_one_debouncer_sync() {
        resources_subscribe_racing_last_lane_close_keeps_one_debouncer();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn resources_subscribe_racing_last_lane_close_keeps_one_debouncer() {
        let (reg, lanes, notifier) = wired();
        let uri = "shell://race/output";
        for _round in 0..200_u16 {
            let sub = lanes
                .open_lane(uri.into(), ResourceKind::Shell, "race".into(), policy(None))
                .await
                .unwrap();
            DebouncerActivator::ensure_for_uri(reg.as_ref(), uri);
            let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-sub-race");
            let reg_s = Arc::clone(&reg);
            let peer_s = Arc::clone(&peer);
            let subscriber = tokio::spawn(async move {
                SubscriberRegistryAsync::subscribe(
                    reg_s.as_ref(),
                    ResourceKind::Shell,
                    "race".into(),
                    uri.into(),
                    peer_s,
                )
                .await
                .unwrap();
            });
            let lanes_c = Arc::clone(&lanes);
            let sub_c = sub.clone();
            let closer = tokio::spawn(async move {
                lanes_c.close_lane(&sub_c).await.unwrap();
            });
            subscriber.await.unwrap();
            closer.await.unwrap();
            assert_live_task(&reg);
            assert_one_delivery(&reg, &notifier, "peer-sub-race").await;
            assert!(SubscriberRegistryAsync::unsubscribe(reg.as_ref(), &peer.id(), uri).await);
            assert!(reg.debounce_tasks.is_empty());
        }
    }

    #[test]
    fn peer_unsubscribe_racing_sub_open_keeps_one_debouncer_sync() {
        peer_unsubscribe_racing_sub_open_keeps_one_debouncer();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn peer_unsubscribe_racing_sub_open_keeps_one_debouncer() {
        let (reg, lanes, notifier) = wired();
        let uri = "shell://race/output";
        for _ in 0..200_u16 {
            let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-race");
            reg.subscribe_known_id(
                ResourceKind::Shell,
                "race",
                uri,
                Arc::clone(&peer),
                SubId::new("legacy".into()),
            )
            .unwrap();
            DebouncerActivator::ensure_for_uri(reg.as_ref(), uri);
            let reg_u = Arc::clone(&reg);
            let peer_u = Arc::clone(&peer);
            let unsubscriber = tokio::spawn(async move {
                SubscriberRegistryAsync::unsubscribe(reg_u.as_ref(), &peer_u.id(), uri).await;
            });
            let open_reg = Arc::clone(&reg);
            let open_lanes = Arc::clone(&lanes);
            let opener = tokio::spawn(async move {
                let lane = open_lanes
                    .open_lane(
                        uri.into(),
                        ResourceKind::Shell,
                        "race".into(),
                        policy(Some(StubPeer::new("peer-lane"))),
                    )
                    .await
                    .unwrap();
                DebouncerActivator::ensure_for_uri(open_reg.as_ref(), uri);
                lane
            });
            unsubscriber.await.unwrap();
            let lane = opener.await.unwrap();
            assert_live_task(&reg);
            assert_one_delivery(&reg, &notifier, "peer-lane").await;
            lanes.close_lane(&lane).await.unwrap();
            assert!(reg.debounce_tasks.is_empty());
        }
    }

    /// Dirty-gate, cooldown and keepalive acceptance tests.
    mod pacing {
        use super::RecordingNotifier;
        use super::*;
        use crate::adapters::subscription::memory_registry::DebouncerChannels;
        use crate::adapters::subscription::memory_registry::DebouncerConfig;
        use crate::adapters::subscription::memory_registry::FlushState;
        use crate::adapters::subscription::memory_registry::MemoryRegistry;
        use crate::adapters::subscription::memory_registry::ResourceKind;
        use crate::adapters::subscription::memory_registry::debouncer_task;
        use crate::adapters::subscription::memory_registry::format_uri;
        use std::sync::Mutex;

        use crate::adapters::subscription::memory_registry::tests::registry;
        use crate::ports::notifier::LaneNotifierBridge;
        use std::future::Future;
        use std::pin::Pin;
        use std::sync::Arc;
        use std::time::Duration;
        use tokio::sync::Notify;

        #[derive(Debug, Default)]
        struct RecordingBridge {
            events: Mutex<Vec<(String, usize)>>,
        }

        impl RecordingBridge {
            fn count(&self, uri: &str) -> usize {
                self.events
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|(seen, _)| seen == uri)
                    .count()
            }

            fn last_bytes(&self, uri: &str) -> Option<usize> {
                self.events
                    .lock()
                    .unwrap()
                    .iter()
                    .rev()
                    .find(|(seen, _)| seen == uri)
                    .map(|(_, bytes)| *bytes)
            }
        }

        impl LaneNotifierBridge for RecordingBridge {
            fn notify_lanes<'a>(
                &'a self,
                uri: &'a str,
                bytes_added: usize,
            ) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
                Box::pin(async move {
                    self.events
                        .lock()
                        .unwrap()
                        .push((uri.to_string(), bytes_added));
                })
            }
        }

        const fn cfg(
            debounce_ms: u64,
            force_flush_ms: u64,
            keepalive_s: u64,
            cooldown_ms: u64,
        ) -> DebouncerConfig {
            DebouncerConfig {
                debounce_ms,
                force_flush_ms,
                keepalive_s,
                cooldown_ms,
            }
        }

        fn spawn(
            reg: &Arc<MemoryRegistry<RecordingNotifier>>,
            id: &str,
            cfg: DebouncerConfig,
        ) -> Arc<FlushState> {
            let state = Arc::new(FlushState::new());
            let waker = Arc::new(Notify::new());
            let flush_now = Arc::new(Notify::new());
            reg.wakers[ResourceKind::Shell.index()].insert(id.to_string(), Arc::clone(&waker));
            reg.flush_now[ResourceKind::Shell.index()]
                .insert(id.to_string(), Arc::clone(&flush_now));
            reg.bytes_since_flush[ResourceKind::Shell.index()]
                .insert(id.to_string(), Arc::clone(&state));
            let channels = DebouncerChannels {
                waker,
                flush_now,
                state: Arc::clone(&state),
            };
            tokio::spawn(debouncer_task(
                Arc::clone(reg),
                format_uri(ResourceKind::Shell, id),
                channels,
                cfg,
            ));
            state
        }

        fn wired() -> (Arc<MemoryRegistry<RecordingNotifier>>, Arc<RecordingBridge>) {
            let reg = registry();
            let bridge = Arc::new(RecordingBridge::default());
            let installed: Arc<dyn LaneNotifierBridge> =
                Arc::clone(&bridge) as Arc<dyn LaneNotifierBridge>;
            reg.install_lane_bridge(installed);
            (reg, bridge)
        }

        fn wired_with(
            threshold: usize,
        ) -> (Arc<MemoryRegistry<RecordingNotifier>>, Arc<RecordingBridge>) {
            let reg = MemoryRegistry::with_flush_bytes_threshold(
                Arc::new(RecordingNotifier::default()),
                threshold,
            );
            let bridge = Arc::new(RecordingBridge::default());
            let installed: Arc<dyn LaneNotifierBridge> =
                Arc::clone(&bridge) as Arc<dyn LaneNotifierBridge>;
            reg.install_lane_bridge(installed);
            (reg, bridge)
        }

        async fn wait_for_count(bridge: &RecordingBridge, uri: &str, wanted: usize) {
            let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
            loop {
                if bridge.count(uri) >= wanted {
                    return;
                }
                assert!(
                    tokio::time::Instant::now() < deadline,
                    "timed out waiting for {wanted} notification(s)"
                );
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        }

        #[test]
        fn waker_flush_with_no_pending_bytes_is_silent_sync() {
            waker_flush_with_no_pending_bytes_is_silent();
        }

        #[tokio::test(flavor = "current_thread")]
        async fn waker_flush_with_no_pending_bytes_is_silent() {
            let (reg, bridge) = wired();
            let id = "pace-waker-clean";
            let uri = format_uri(ResourceKind::Shell, id);
            spawn(&reg, id, cfg(20, 60_000, 30, 0));
            let payload = vec![b'x'; reg.flush_bytes_threshold().max(1)];
            SubscriberRegistryPort::poke(reg.as_ref(), ResourceKind::Shell, id);
            SubscriberRegistryPort::record_bytes(
                reg.as_ref(),
                ResourceKind::Shell,
                id,
                payload.len(),
            );
            wait_for_count(&bridge, &uri, 1).await;
            tokio::time::sleep(Duration::from_millis(150)).await;
            assert_eq!(
                bridge.count(&uri),
                1,
                "the stale waker permit must be silent"
            );
        }

        #[test]
        fn zero_byte_poke_delivers_once_sync() {
            zero_byte_poke_delivers_once();
        }

        #[tokio::test(flavor = "current_thread")]
        async fn zero_byte_poke_delivers_once() {
            let (reg, bridge) = wired();
            let id = "pace-poke-zero";
            let uri = format_uri(ResourceKind::Shell, id);
            spawn(&reg, id, cfg(20, 60_000, 30, 0));
            SubscriberRegistryPort::poke(reg.as_ref(), ResourceKind::Shell, id);
            wait_for_count(&bridge, &uri, 1).await;
            tokio::time::sleep(Duration::from_millis(150)).await;
            assert_eq!(bridge.count(&uri), 1);
            assert_eq!(bridge.last_bytes(&uri), Some(0));
        }

        #[test]
        fn stale_poke_permit_after_a_broadcast_is_silent_sync() {
            stale_poke_permit_after_a_broadcast_is_silent();
        }

        #[tokio::test(flavor = "current_thread")]
        async fn stale_poke_permit_after_a_broadcast_is_silent() {
            let (reg, bridge) = wired();
            let id = "pace-poke-stale";
            let uri = format_uri(ResourceKind::Shell, id);
            spawn(&reg, id, cfg(20, 60_000, 30, 0));
            SubscriberRegistryPort::poke(reg.as_ref(), ResourceKind::Shell, id);
            SubscriberRegistryPort::poke(reg.as_ref(), ResourceKind::Shell, id);
            wait_for_count(&bridge, &uri, 1).await;
            tokio::time::sleep(Duration::from_millis(150)).await;
            assert_eq!(bridge.count(&uri), 1, "one pending window, one delivery");
        }

        #[test]
        fn threshold_crossing_during_debounce_yields_one_notification_sync() {
            threshold_crossing_during_debounce_yields_one_notification();
        }

        #[tokio::test(flavor = "current_thread")]
        async fn threshold_crossing_during_debounce_yields_one_notification() {
            let (reg, bridge) = wired();
            let id = "pace-crossing";
            let uri = format_uri(ResourceKind::Shell, id);
            spawn(&reg, id, cfg(20, 60_000, 30, 0));
            let payload = vec![b'x'; reg.flush_bytes_threshold().max(1)];
            SubscriberRegistryPort::record_bytes(
                reg.as_ref(),
                ResourceKind::Shell,
                id,
                payload.len(),
            );
            SubscriberRegistryPort::poke(reg.as_ref(), ResourceKind::Shell, id);
            wait_for_count(&bridge, &uri, 1).await;
            tokio::time::sleep(Duration::from_millis(150)).await;
            assert_eq!(bridge.count(&uri), 1);
        }

        #[test]
        fn zero_threshold_still_delivers_pending_bytes_sync() {
            zero_threshold_still_delivers_pending_bytes();
        }

        #[tokio::test(flavor = "current_thread")]
        async fn zero_threshold_still_delivers_pending_bytes() {
            let (reg, bridge) = wired_with(0);
            let id = "pace-zero-threshold";
            let uri = format_uri(ResourceKind::Shell, id);
            spawn(&reg, id, cfg(20, 60_000, 30, 0));
            SubscriberRegistryPort::record_bytes(reg.as_ref(), ResourceKind::Shell, id, 64);
            SubscriberRegistryPort::poke(reg.as_ref(), ResourceKind::Shell, id);
            wait_for_count(&bridge, &uri, 1).await;
            assert_eq!(bridge.last_bytes(&uri), Some(64));
            tokio::time::sleep(Duration::from_millis(150)).await;
            assert_eq!(bridge.count(&uri), 1);
        }

        #[test]
        fn force_flush_with_no_pending_bytes_is_silent_sync() {
            force_flush_with_no_pending_bytes_is_silent();
        }

        #[tokio::test(flavor = "current_thread")]
        async fn force_flush_with_no_pending_bytes_is_silent() {
            let (reg, bridge) = wired();
            let id = "pace-force-clean";
            let uri = format_uri(ResourceKind::Shell, id);
            spawn(&reg, id, cfg(60_000, 50, 30, 0));
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert_eq!(bridge.count(&uri), 0);
        }

        #[test]
        fn force_flush_delivers_pending_bytes_sync() {
            force_flush_delivers_pending_bytes();
        }

        #[tokio::test(flavor = "current_thread")]
        async fn force_flush_delivers_pending_bytes() {
            let (reg, bridge) = wired();
            let id = "pace-force-pending";
            let uri = format_uri(ResourceKind::Shell, id);
            spawn(&reg, id, cfg(60_000, 50, 30, 0));
            SubscriberRegistryPort::record_bytes(reg.as_ref(), ResourceKind::Shell, id, 16);
            wait_for_count(&bridge, &uri, 1).await;
            assert_eq!(bridge.last_bytes(&uri), Some(16));
            tokio::time::sleep(Duration::from_millis(150)).await;
            assert_eq!(bridge.count(&uri), 1);
        }

        #[test]
        fn force_flush_delivers_a_zero_threshold_write_sync() {
            force_flush_delivers_a_zero_threshold_write();
        }

        #[tokio::test(flavor = "current_thread")]
        async fn force_flush_delivers_a_zero_threshold_write() {
            let (reg, bridge) = wired_with(0);
            let id = "pace-force-zero";
            let uri = format_uri(ResourceKind::Shell, id);
            spawn(&reg, id, cfg(60_000, 50, 30, 0));
            SubscriberRegistryPort::record_bytes(reg.as_ref(), ResourceKind::Shell, id, 32);
            wait_for_count(&bridge, &uri, 1).await;
            assert_eq!(bridge.last_bytes(&uri), Some(32));
        }

        #[test]
        fn keepalive_fires_on_an_idle_resource_sync() {
            keepalive_fires_on_an_idle_resource();
        }

        #[tokio::test(flavor = "current_thread")]
        async fn keepalive_fires_on_an_idle_resource() {
            let (reg, bridge) = wired();
            let id = "pace-keepalive-idle";
            let uri = format_uri(ResourceKind::Shell, id);
            spawn(&reg, id, cfg(60_000, 60_000, 1, 0));
            wait_for_count(&bridge, &uri, 1).await;
            tokio::time::sleep(Duration::from_millis(100)).await;
            assert_eq!(reg.byte_flush_total(), 0);
        }

        #[test]
        fn keepalive_clears_a_pending_window_sync() {
            keepalive_clears_a_pending_window();
        }

        #[tokio::test(flavor = "current_thread")]
        async fn keepalive_clears_a_pending_window() {
            let (reg, bridge) = wired();
            let id = "pace-keepalive-clears";
            let uri = format_uri(ResourceKind::Shell, id);
            spawn(&reg, id, cfg(60_000, 60_000, 1, 0));
            SubscriberRegistryPort::record_bytes(reg.as_ref(), ResourceKind::Shell, id, 16);
            wait_for_count(&bridge, &uri, 1).await;
            assert_eq!(bridge.last_bytes(&uri), Some(16));
            tokio::time::sleep(Duration::from_millis(1_200)).await;
            assert_eq!(
                bridge.last_bytes(&uri),
                Some(0),
                "the keepalive cleared the window"
            );
        }

        #[test]
        fn flush_now_is_rate_limited_to_the_cooldown_sync() {
            flush_now_is_rate_limited_to_the_cooldown();
        }

        #[tokio::test(flavor = "current_thread")]
        async fn flush_now_is_rate_limited_to_the_cooldown() {
            let (reg, bridge) = wired_with(65_536);
            let id = "pace-cooldown";
            let uri = format_uri(ResourceKind::Shell, id);
            spawn(&reg, id, cfg(60_000, 60_000, 30, 60));
            let deadline = tokio::time::Instant::now() + Duration::from_millis(200);
            let mut pushes = 0_usize;
            while tokio::time::Instant::now() < deadline {
                SubscriberRegistryPort::record_bytes(reg.as_ref(), ResourceKind::Shell, id, 65_536);
                pushes += 1;
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
            tokio::time::sleep(Duration::from_millis(120)).await;
            let delivered = bridge.count(&uri);
            assert!(
                pushes >= 6,
                "the burst must run for the whole window; pushes {pushes}"
            );
            assert!(
                (2..=12).contains(&delivered),
                "cooldown must limit the burst; delivered {delivered}"
            );
            assert!(
                delivered < pushes,
                "cooldown must drop deliveries; delivered {delivered}, pushes {pushes}"
            );
        }

        #[test]
        fn bytes_recorded_during_cooldown_are_delivered_at_the_end_sync() {
            bytes_recorded_during_cooldown_are_delivered_at_the_end();
        }

        #[tokio::test(flavor = "current_thread")]
        async fn bytes_recorded_during_cooldown_are_delivered_at_the_end() {
            let (reg, bridge) = wired_with(1_024);
            let id = "pace-cooldown-bytes";
            let uri = format_uri(ResourceKind::Shell, id);
            spawn(&reg, id, cfg(60_000, 60_000, 30, 100));
            SubscriberRegistryPort::record_bytes(reg.as_ref(), ResourceKind::Shell, id, 1_024);
            SubscriberRegistryPort::record_bytes(reg.as_ref(), ResourceKind::Shell, id, 2_048);
            wait_for_count(&bridge, &uri, 1).await;
            assert_eq!(bridge.last_bytes(&uri), Some(3_072));
        }

        #[test]
        fn flush_now_with_a_stale_permit_is_silent_sync() {
            flush_now_with_a_stale_permit_is_silent();
        }

        #[tokio::test(flavor = "current_thread")]
        async fn flush_now_with_a_stale_permit_is_silent() {
            let (reg, bridge) = wired_with(1_024);
            let id = "pace-cooldown-stale";
            let uri = format_uri(ResourceKind::Shell, id);
            spawn(&reg, id, cfg(60_000, 60_000, 30, 100));
            SubscriberRegistryPort::record_bytes(reg.as_ref(), ResourceKind::Shell, id, 1_024);
            SubscriberRegistryPort::record_bytes(reg.as_ref(), ResourceKind::Shell, id, 1_024);
            wait_for_count(&bridge, &uri, 1).await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert_eq!(bridge.count(&uri), 1);
        }
    }

    /// Resource-end operation: idempotence, races, map cleanup and release.
    mod resource_end {
        use super::*;
        use crate::adapters::id_generator::uuid::UuidIds;
        use crate::adapters::subscription::lane_bridge::LaneFanoutBridge;
        use crate::adapters::subscription::lane_bridge::install_lane_lifetime;
        use crate::adapters::subscription::memory_registry::tests::StubPeer;
        use crate::ports::subscriber_lane::SubscriberLanePort;

        use crate::adapters::subscription::memory_registry::tests::all_empty;
        use crate::adapters::subscription::subscriber_lane::SubscriberLaneAdapter;
        use crate::domain::filter_rule::FilterRule;
        use crate::domain::lag_policy::LagPolicy;
        use crate::domain::subscription_lifetime::SubscriptionLifetime;
        use crate::ports::lane_policy::LanePolicy;
        use crate::ports::notifier::PeerHandle;

        fn lanes() -> Arc<SubscriberLaneAdapter<UuidIds>> {
            SubscriberLaneAdapter::new(Arc::new(UuidIds), 16, 16, 64)
        }

        fn lane_policy(peer: Option<Arc<dyn PeerHandle>>) -> LanePolicy {
            LanePolicy {
                lag_policy: LagPolicy::Snapshot,
                lifetime: SubscriptionLifetime::Manual,
                filter: FilterRule::None,
                buffer_size: 16,
                peer,
            }
        }

        fn wired() -> (
            Arc<MemoryRegistry<RecordingNotifier>>,
            Arc<SubscriberLaneAdapter<UuidIds>>,
            Arc<RecordingNotifier>,
        ) {
            let notifier = Arc::new(RecordingNotifier::default());
            let reg = MemoryRegistry::new(Arc::clone(&notifier));
            let lanes = lanes();
            reg.install_lane_bridge(LaneFanoutBridge::with_inline_max(
                Arc::clone(&lanes),
                Arc::clone(&notifier),
                1024,
            ));
            install_lane_lifetime(&reg, &lanes, |_| {});
            (reg, lanes, notifier)
        }

        async fn wait_until(mut condition: impl FnMut() -> bool) {
            let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
            while !condition() {
                assert!(
                    tokio::time::Instant::now() < deadline,
                    "condition not reached in time"
                );
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        }

        fn assert_no_resource_state(reg: &MemoryRegistry<RecordingNotifier>, uri: &str) {
            assert!(all_empty(&reg.wakers), "wakers not empty");
            assert!(all_empty(&reg.flush_now), "flush_now not empty");
            assert!(all_empty(&reg.bytes_since_flush), "gate not empty");
            assert!(all_empty(&reg.sequence_counters), "sequences not empty");
            assert!(all_empty(&reg.event_tails), "event tails not empty");
            assert!(reg.debounce_tasks.is_empty(), "debouncer task left");
            assert_eq!(reg.subscribers_for_uri(uri), 0, "subscriber left");
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn finish_without_pending_window_inserts_no_gate() {
            // The terminal read must not lazily create a `FlushState`
            // that the cleanup removes again.
            let reg = MemoryRegistry::new(Arc::new(RecordingNotifier::default()));
            reg.finish_resource(ResourceKind::Command, "never-written")
                .await;
            assert!(all_empty(&reg.bytes_since_flush));
            assert!(all_empty(&reg.sequence_counters));
            assert!(all_empty(&reg.event_tails));
        }

        #[test]
        fn double_terminal_is_a_noop_sync() {
            double_terminal_is_a_noop();
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn double_terminal_is_a_noop() {
            let notifier = Arc::new(RecordingNotifier::default());
            let reg = MemoryRegistry::new(Arc::clone(&notifier));
            let uri = "command://double-terminal/output";
            let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-double");
            let _ = reg
                .subscribe(
                    ResourceKind::Command,
                    "double-terminal".to_string(),
                    uri.to_string(),
                    peer,
                )
                .await;
            reg.record_bytes(ResourceKind::Command, "double-terminal", 8);
            reg.finish_resource(ResourceKind::Command, "double-terminal")
                .await;
            reg.finish_resource(ResourceKind::Command, "double-terminal")
                .await;
            let events = notifier.events.lock().unwrap();
            assert_eq!(events.len(), 1, "exactly one final notification");
            drop(events);
            assert_no_resource_state(&reg, uri);
        }

        #[test]
        fn terminal_racing_open_leaves_one_live_consumer_sync() {
            terminal_racing_open_leaves_one_live_consumer();
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn terminal_racing_open_leaves_one_live_consumer() {
            let (reg, _lanes, _notifier) = wired();
            for round in 0..200_u32 {
                let id = format!("race-open-{round}");
                let uri = format_uri(ResourceKind::Command, &id);
                let old: Arc<dyn PeerHandle> = StubPeer::new("peer-old");
                let _ = reg
                    .subscribe(ResourceKind::Command, id.clone(), uri.clone(), old)
                    .await
                    .expect("old consumer subscribes");
                reg.end_resource(ResourceKind::Command, &id);
                let fresh: Arc<dyn PeerHandle> = StubPeer::new("peer-new");
                let _fresh_sub = reg
                    .subscribe_known_id(
                        ResourceKind::Command,
                        &id,
                        &uri,
                        Arc::clone(&fresh),
                        SubId::new(format!("sub-{round}")),
                    )
                    .expect("racing open");
                // The cleanup may close the racing consumer; either way it
                // converges on a consistent (subscriber, task) pair with no
                // survivor of the old state. Wait for it to stay put.
                let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
                let mut stable = 0_u8;
                let mut last: Option<(usize, usize)> = None;
                while stable < 4 {
                    let subscribers = reg.subscribers_for_uri(&uri);
                    let tasks = usize::from(reg.has_debouncer(ResourceKind::Command, &id));
                    last = Some((subscribers, tasks));
                    // Both consumers can overlap while the cleanup is in
                    // flight; one task serves both.
                    assert!(subscribers <= 2, "round {round}: leaked subscriber");
                    assert!(tasks <= 1, "round {round}: orphaned debouncer");
                    if subscribers <= 1 && subscribers == tasks {
                        stable = stable.saturating_add(1);
                    } else {
                        stable = 0;
                    }
                    assert!(
                        tokio::time::Instant::now() < deadline,
                        "round {round}: cleanup did not settle"
                    );
                    tokio::time::sleep(Duration::from_millis(3)).await;
                }
                if last.is_some_and(|(subscribers, _)| subscribers == 1) {
                    // The racing consumer won: exactly one task serves it.
                    assert_eq!(
                        last.map(|(_, tasks)| tasks),
                        Some(1),
                        "round {round}: surviving consumer lost its task"
                    );
                    assert!(
                        SubscriberRegistryAsync::unsubscribe(reg.as_ref(), &fresh.id(), &uri).await
                    );
                } else {
                    // The cleanup won; a genuinely new consumer gets
                    // exactly one task and one subscription.
                    let later: Arc<dyn PeerHandle> = StubPeer::new("peer-later");
                    reg.subscribe_known_id(
                        ResourceKind::Command,
                        &id,
                        &uri,
                        Arc::clone(&later),
                        SubId::new(format!("later-{round}")),
                    )
                    .expect("later open");
                    assert_eq!(reg.subscribers_for_uri(&uri), 1, "round {round}");
                    assert!(
                        reg.has_debouncer(ResourceKind::Command, &id),
                        "round {round}"
                    );
                    assert!(
                        SubscriberRegistryAsync::unsubscribe(reg.as_ref(), &later.id(), &uri).await
                    );
                }
                assert_eq!(reg.subscribers_for_uri(&uri), 0);
                assert!(!reg.has_debouncer(ResourceKind::Command, &id));
            }
        }

        #[test]
        fn terminal_racing_close_is_idempotent_sync() {
            terminal_racing_close_is_idempotent();
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn terminal_racing_close_is_idempotent() {
            let notifier = Arc::new(RecordingNotifier::default());
            let reg = MemoryRegistry::new(Arc::clone(&notifier));
            for round in 0..200_u32 {
                let id = format!("race-close-{round}");
                let uri = format_uri(ResourceKind::Command, &id);
                let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-race-close");
                let _ = reg
                    .subscribe(ResourceKind::Command, id.clone(), uri.clone(), peer)
                    .await
                    .expect("consumer subscribes");
                reg.record_bytes(ResourceKind::Command, &id, 8);
                tokio::join!(
                    reg.finish_resource(ResourceKind::Command, &id),
                    reg.finish_resource(ResourceKind::Command, &id),
                );
                assert_eq!(
                    notifier.events.lock().unwrap().len(),
                    round as usize + 1,
                    "at most one final notification per round"
                );
                assert_no_resource_state(&reg, &uri);
            }
        }

        #[test]
        fn resource_end_removes_every_per_resource_map_sync() {
            resource_end_removes_every_per_resource_map();
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn resource_end_removes_every_per_resource_map() {
            let (reg, lanes, _notifier) = wired();
            for i in 0..8_u8 {
                let id = format!("end-{i}");
                let uri = format_uri(ResourceKind::Command, &id);
                let peer: Arc<dyn PeerHandle> = StubPeer::new(&format!("peer-end-{i}"));
                lanes
                    .open_lane(
                        uri.clone(),
                        ResourceKind::Command,
                        id.clone(),
                        lane_policy(Some(Arc::clone(&peer))),
                    )
                    .await
                    .expect("lane opens");
                reg.subscribe_known_id(
                    ResourceKind::Command,
                    &id,
                    &uri,
                    peer,
                    SubId::new(format!("sub-end-{i}")),
                )
                .expect("peer subscribes");
                reg.record_bytes(ResourceKind::Command, &id, 12);
                let _ = reg.next_seq(ResourceKind::Command, &id);
                reg.finish_resource(ResourceKind::Command, &id).await;
                assert_no_resource_state(&reg, &uri);
                assert!(reg.peer_progress.is_empty(), "peer cursor left");
                assert!(reg.sub_progress.is_empty(), "sub cursor left");
                assert!(lanes.list_subs().is_empty(), "lane left");
            }
        }

        #[test]
        fn post_terminal_read_restarts_at_zero_sync() {
            post_terminal_read_restarts_at_zero();
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn post_terminal_read_restarts_at_zero() {
            let reg = MemoryRegistry::new(Arc::new(RecordingNotifier::default()));
            let uri = "command://post-terminal/output";
            let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-post");
            let _ = reg
                .subscribe(
                    ResourceKind::Command,
                    "post-terminal".to_string(),
                    uri.to_string(),
                    Arc::clone(&peer),
                )
                .await;
            let peer_id = peer.id();
            let _ = reg.advance_peer_cursor(&peer_id, uri, 5);
            assert_eq!(reg.peer_byte_cursor(&peer_id, uri), 5);
            reg.finish_resource(ResourceKind::Command, "post-terminal")
                .await;
            assert_eq!(
                reg.peer_byte_cursor(&peer_id, uri),
                0,
                "the first read after a terminal restarts at zero"
            );
            assert_eq!(reg.advance_peer_cursor(&peer_id, uri, 3), 3);
        }

        #[test]
        fn sub_close_removes_the_peer_cursor_sync() {
            sub_close_removes_the_peer_cursor();
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn sub_close_removes_the_peer_cursor() {
            let (reg, lanes, _notifier) = wired();
            let uri = "shell://sub-close-cursor/output";
            let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-close");
            let peer_id = peer.id();
            let sub_id = lanes
                .open_lane(
                    uri.to_string(),
                    ResourceKind::Shell,
                    "sub-close-cursor".to_string(),
                    lane_policy(Some(Arc::clone(&peer))),
                )
                .await
                .expect("lane opens");
            // No peer subscription here: the peer cursor must go with its
            // last lane alone.
            let _ = reg.advance_peer_cursor(&peer_id, uri, 9);
            let _ = reg.advance_sub_cursor(&sub_id, uri, 9);
            lanes.close_lane(&sub_id).await.expect("lane closes");
            assert!(
                !reg.peer_progress.contains_key(&(peer_id, uri.to_string())),
                "peer cursor must go with its last lane"
            );
            assert!(
                !reg.sub_progress.contains_key(&(sub_id, uri.to_string())),
                "sub cursor must go with its lane"
            );
        }

        #[test]
        fn terminal_cleanup_holds_no_strong_cycle_sync() {
            terminal_cleanup_holds_no_strong_cycle();
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn terminal_cleanup_holds_no_strong_cycle() {
            let notifier = Arc::new(RecordingNotifier::default());
            let lanes = lanes();
            let weak_lanes = Arc::downgrade(&lanes);
            let weak_registry = {
                let reg = MemoryRegistry::new(Arc::clone(&notifier));
                let bridge = LaneFanoutBridge::with_inline_max(
                    Arc::clone(&lanes),
                    Arc::clone(&notifier),
                    1024,
                );
                reg.install_lane_bridge(bridge);
                install_lane_lifetime(&reg, &lanes, |_| {});
                let weak_registry = Arc::downgrade(&reg);
                let uri = "shell://cycle/output".to_string();
                let peer: Arc<dyn PeerHandle> = StubPeer::new("peer-cycle");
                lanes
                    .open_lane(
                        uri.clone(),
                        ResourceKind::Shell,
                        "cycle".to_string(),
                        lane_policy(Some(Arc::clone(&peer))),
                    )
                    .await
                    .expect("lane opens");
                reg.subscribe_known_id(
                    ResourceKind::Shell,
                    "cycle",
                    &uri,
                    peer,
                    SubId::new("cycle-sub".to_string()),
                )
                .expect("peer subscribes");
                reg.end_resource(ResourceKind::Shell, "cycle");
                wait_until(|| {
                    !reg.has_debouncer(ResourceKind::Shell, "cycle")
                        && reg.subscribers_for_uri(&uri) == 0
                })
                .await;
                weak_registry
            };
            drop(lanes);
            drop(notifier);
            wait_until(|| weak_registry.upgrade().is_none() && weak_lanes.upgrade().is_none())
                .await;
        }
    }
}
