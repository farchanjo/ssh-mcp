//! Subscription registry powering MCP `resources/subscribe` for the five
//! ssh-mcp resource schemes.
//!
//! ## Architecture
//!
//! - One [`SubscriptionRegistry`] global instance ([`SUBSCRIPTION_REGISTRY`]).
//! - Per URI (e.g. `shell://abc/output`), a `Vec<SubscriberHandle>` keyed in
//!   a `DashMap` for shard-locked O(1) insert/remove.
//! - Per `(peer_id, uri)` tuple, an [`Arc<PeerProgress>`] cursor tracking
//!   how many bytes the peer has consumed plus the last sequence it has
//!   acknowledged (delta semantics for `resources/read?cursor=auto`).
//! - Per resource (`(ResourceKind, ResourceId)`), one debouncer task that
//!   coalesces wakeups in a configurable window and emits a single
//!   `notifications/resources/updated` per window. A force-flush ticker and
//!   a keepalive ticker guarantee progress even when no fresh chunks
//!   arrive.
//!
//! ## Backpressure features (A + B + D)
//!
//! - **A. Sequence numbers** — every `OutputChunk`, `ProgressEvent`,
//!   `HealthEvent`, `ForwardEvent` carries a `seq: u64` allocated from a
//!   per-resource [`AtomicU64`]. The registry exposes `current_seq` per
//!   resource so `resources/read._meta.last_seq` can be reported and
//!   subscribers can detect gaps after a `Lagged` recovery.
//! - **B. Keepalive** — per-resource ticker emits a notification every
//!   `SSH_NOTIFY_KEEPALIVE_S` even when no new data arrives.
//! - **D. Cumulative chunks** — the debouncer collapses N producer chunks
//!   into a single `notifications/resources/updated` per debounce window.
//!   Subscribers see one notification per window regardless of producer
//!   chatter; `resources/read` does the actual coalescing of bytes.

use crate::adapters::capability::registry::CapabilityRegistry;
use crate::adapters::config::internal::{
    flush_now_ms, force_flush_ms, notify_debounce_ms, notify_flush_bytes, notify_keepalive_secs,
};
use crate::adapters::notifier::rmcp_peer::PeerTable;
use crate::adapters::subscription::flush_state::FlushState;
use crate::ports::notifier::ProducerForwarder;
use crate::ports::resource_kind::ResourceKind as PortResourceKind;
use arc_swap::ArcSwap;
use dashmap::DashMap;
use rmcp::Peer;
use rmcp::RoleServer;
use rmcp::model::ResourceUpdatedNotificationParam;
use std::array;
use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tokio::time::{self, Instant, MissedTickBehavior, interval};
use tokio_util::sync::CancellationToken;
use tracing::debug;

/// Resource scheme handled by the subscription registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceKind {
    /// `shell://<id>/output`
    Shell,
    /// `command://<id>/output`
    Command,
    /// `transfer://<id>/progress`
    Transfer,
    /// `session://<id>/health`
    Session,
    /// `forward://<id>/events`
    Forward,
    /// `serial://<id>/output` — UART / TTY / COM (v5.2; ADR 0009).
    Serial,
    /// `rsync://<id>/progress` — ADR 0011 hybrid transport (v7.0).
    Rsync,
}

impl ResourceKind {
    /// Number of resource kinds, i.e. the length of a per-kind array.
    pub const COUNT: usize = 7;

    /// Dense array index for this kind.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Shell => 0,
            Self::Command => 1,
            Self::Transfer => 2,
            Self::Session => 3,
            Self::Forward => 4,
            Self::Serial => 5,
            Self::Rsync => 6,
        }
    }
}

/// Map the legacy module's [`ResourceKind`] onto the hexagonal port
/// [`PortResourceKind`]. The two enums keep the same variants; the
/// conversion is exhaustive.
const fn kind_to_port(kind: ResourceKind) -> PortResourceKind {
    match kind {
        ResourceKind::Shell => PortResourceKind::Shell,
        ResourceKind::Command => PortResourceKind::Command,
        ResourceKind::Transfer => PortResourceKind::Transfer,
        ResourceKind::Session => PortResourceKind::Session,
        ResourceKind::Forward => PortResourceKind::Forward,
        ResourceKind::Serial => PortResourceKind::Serial,
        ResourceKind::Rsync => PortResourceKind::Rsync,
    }
}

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

/// Per-`(peer, uri)` cursor state shared with `resources/read`.
#[derive(Debug, Default)]
pub struct PeerProgress {
    /// Byte offset already consumed by the peer (head-pagination cursor).
    pub byte_cursor: AtomicU64,
    /// Highest sequence number the peer has observed. `0` means "no events
    /// seen yet" — sequences allocated by [`SubscriptionRegistry::next_seq`]
    /// always start at `1`.
    pub last_seq_seen: AtomicU64,
}

type ResourceKey = (ResourceKind, String);
type PeerUriKey = (String, String);

/// Lock-free subscription registry. Singleton via [`SUBSCRIPTION_REGISTRY`].
pub struct SubscriptionRegistry {
    /// `uri` -> list of subscriber handles.
    subscribers: DashMap<String, Vec<SubscriberHandle>>,
    /// `(peer_id, uri)` -> shared cursor state.
    peer_progress: DashMap<PeerUriKey, Arc<PeerProgress>>,
    /// `(kind, resource_id)` -> running debouncer task.
    debounce_tasks: DashMap<ResourceKey, JoinHandle<()>>,
    /// `kind[index()]` -> `resource_id` -> sequence counter (allocate via
    /// [`Self::next_seq`]).
    sequence_counters: [DashMap<String, Arc<AtomicU64>>; ResourceKind::COUNT],
    /// `kind[index()]` -> `resource_id` -> wakeup notify shared with the
    /// debouncer.
    wakers: [DashMap<String, Arc<Notify>>; ResourceKind::COUNT],
    /// ADR 0006 Amendment 1 — `kind[index()]` -> `resource_id` ->
    /// immediate-flush notify. Fired by [`Self::record_bytes`] when the
    /// per-resource byte counter crosses `SSH_NOTIFY_FLUSH_BYTES`.
    flush_now: [DashMap<String, Arc<Notify>>; ResourceKind::COUNT],
    /// ADR 0006 Amendment 1 — `kind[index()]` -> `resource_id` ->
    /// bytes-since-last-broadcast gate (`Relaxed` counter — this is a
    /// coalescing hint).
    bytes_since_flush: [DashMap<String, Arc<FlushState>>; ResourceKind::COUNT],
    /// Cached byte-threshold (`SSH_NOTIFY_FLUSH_BYTES`). Resolved
    /// once at construction. `0` disables byte-threshold entirely.
    flush_bytes_threshold: usize,
    /// ADR 0006 Amendment 1 — process-wide count of byte-triggered
    /// broadcasts.
    byte_triggered_flushes: AtomicU64,
    /// Optional forwarder to the hexagonal `MemoryRegistry`. Composition
    /// root installs an impl so legacy producer pokes / byte deltas
    /// also wake `sub_open` lanes via the lane-fanout bridge.
    forwarder: ArcSwap<Option<Arc<dyn ProducerForwarder>>>,
}

impl SubscriptionRegistry {
    /// Build a fresh empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self {
            subscribers: DashMap::new(),
            peer_progress: DashMap::new(),
            debounce_tasks: DashMap::new(),
            sequence_counters: array::from_fn(|_| DashMap::new()),
            wakers: array::from_fn(|_| DashMap::new()),
            flush_now: array::from_fn(|_| DashMap::new()),
            bytes_since_flush: array::from_fn(|_| DashMap::new()),
            flush_bytes_threshold: notify_flush_bytes(),
            byte_triggered_flushes: AtomicU64::new(0),
            forwarder: ArcSwap::from_pointee(None),
        }
    }

    /// Install (or replace) the producer forwarder. Composition root
    /// wires the hexagonal `MemoryRegistry` here so every legacy
    /// `poke` / `record_bytes` also drives the lane-fanout bridge on
    /// stdio/HTTP transports.
    pub fn install_forwarder(&self, fwd: Arc<dyn ProducerForwarder>) {
        self.forwarder.store(Arc::new(Some(fwd)));
    }

    /// Allocate the next sequence number for `(kind, id)`. Sequences start
    /// at `1` so that a peer's `last_seq_seen == 0` reads as "no events
    /// observed yet".
    #[must_use]
    pub fn next_seq(&self, kind: ResourceKind, id: &str) -> u64 {
        let counter = self.sequence_counter(kind, id);
        counter.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Read the latest allocated sequence number for `(kind, id)` (returns
    /// `0` if [`Self::next_seq`] has never been called for it).
    #[must_use]
    pub fn current_seq(&self, kind: ResourceKind, id: &str) -> u64 {
        self.sequence_counters[kind.index()]
            .get(id)
            .map_or(0, |entry| entry.load(Ordering::Relaxed))
    }

    /// Wake the debouncer for `(kind, id)`. No-op when there is no active
    /// debouncer (i.e. no subscribers). Idempotent: multiple `poke`s inside
    /// the debounce window collapse into a single notification.
    pub fn poke(&self, kind: ResourceKind, id: &str) {
        self.flush_state(kind, id).mark_dirty();
        if let Some(entry) = self.wakers[kind.index()].get(id) {
            entry.notify_one();
        }
        // Forward to hexagonal registry so `sub_open` lanes also
        // see producer pokes (the legacy debouncer fires the legacy
        // peer fanout; the forwarder fires the hexagonal one).
        let fwd = self.forwarder.load_full();
        if let Some(forwarder) = fwd.as_ref() {
            forwarder.forward_poke(kind_to_port(kind), id);
        }
    }

    /// Subscribe `peer` (identified by `peer_id`) to `uri`. The first
    /// subscriber for `(kind, resource_id)` spawns the debouncer task.
    /// Returns `Ok(true)` when this is the first subscriber, `Ok(false)`
    /// otherwise.
    ///
    /// # Errors
    ///
    /// Currently infallible. The `Result` is preserved so future
    /// rate-limit / capacity checks can fail without breaking the API.
    #[allow(
        clippy::needless_pass_by_value,
        reason = "owned strings are stored in the registry; taking by value avoids one clone at each call site"
    )]
    pub fn subscribe(
        &self,
        kind: ResourceKind,
        resource_id: String,
        uri: String,
        peer_id: String,
        peer: Peer<RoleServer>,
    ) -> Result<bool, String> {
        let handle = SubscriberHandle {
            peer_id: peer_id.clone(),
            peer,
            uri: uri.clone(),
            kind,
            resource_id: resource_id.clone(),
        };

        let mut entry = self.subscribers.entry(uri.clone()).or_default();
        // Replace any prior subscription from the same peer on this URI so
        // re-subscribes refresh the live `Peer` handle without duplicates.
        entry.retain(|s| s.peer_id != peer_id);
        entry.push(handle);
        let first_after_drop = entry.len() == 1;
        drop(entry);

        // Ensure the (peer, uri) cursor exists so future `resources/read`
        // calls have somewhere to read/write progress.
        self.peer_progress
            .entry((peer_id, uri))
            .or_insert_with(|| Arc::new(PeerProgress::default()));

        if first_after_drop {
            self.spawn_debouncer(kind, &resource_id);
        }
        Ok(first_after_drop)
    }

    /// Unsubscribe `peer_id` from `uri`. Drops the debouncer task when the
    /// last subscriber leaves.
    pub fn unsubscribe(&self, peer_id: &str, uri: &str) {
        let became_empty = self.subscribers.get_mut(uri).is_some_and(|mut entry| {
            entry.retain(|s| s.peer_id != peer_id);
            entry.is_empty()
        });
        if became_empty {
            self.subscribers.remove(uri);
            if let Some((kind, resource_id)) = parse_uri(uri) {
                self.stop_debouncer(kind, &resource_id);
            }
        }
        self.peer_progress
            .remove(&(peer_id.to_string(), uri.to_string()));
    }

    /// Walk every subscriber and drop the ones whose rmcp transport has
    /// closed. Returns the number of peers dropped. Used by the binary
    /// entry points (`ssh-mcp` and `ssh-mcp-stdio`) as a periodic GC pass
    /// since rmcp 3.11 does not surface a peer-disconnect callback.
    #[must_use]
    pub fn sweep_peers(&self) -> usize {
        // Snapshot a unique set of (peer_id, peer) pairs before mutating —
        // `drop_peer` re-acquires the same shards, so we must release the
        // outer guards first.
        let mut closed_peer_ids: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for entry in &self.subscribers {
            for handle in entry.value() {
                if seen.insert(handle.peer_id.clone()) && handle.peer.is_transport_closed() {
                    closed_peer_ids.push(handle.peer_id.clone());
                }
            }
        }
        let dropped = closed_peer_ids.len();
        for peer_id in closed_peer_ids {
            self.drop_peer(&peer_id);
        }
        dropped
    }

    /// Drop every subscription owned by `peer_id` across all URIs. Stops
    /// debouncer tasks that are now empty.
    pub fn drop_peer(&self, peer_id: &str) {
        // Collect URIs the peer subscribes to (clone keys, drop guards
        // before iterating to avoid `await_holding_lock`).
        let uris: Vec<String> = self
            .subscribers
            .iter()
            .filter_map(|entry| {
                entry
                    .value()
                    .iter()
                    .any(|s| s.peer_id == peer_id)
                    .then(|| entry.key().clone())
            })
            .collect();

        for uri in uris {
            self.unsubscribe(peer_id, &uri);
        }
    }

    /// Get-or-create the cursor entry for `(peer_id, uri)`.
    #[must_use]
    pub fn peer_progress(&self, peer_id: &str, uri: &str) -> Arc<PeerProgress> {
        let key = (peer_id.to_string(), uri.to_string());
        if let Some(entry) = self.peer_progress.get(&key) {
            return Arc::clone(entry.value());
        }
        let progress = Arc::new(PeerProgress::default());
        self.peer_progress
            .entry(key)
            .or_insert_with(|| Arc::clone(&progress));
        progress
    }

    /// Snapshot the subscriber list for `uri`. Returns an empty vec when no
    /// subscribers exist. Caller may `await` after the call returns; the
    /// underlying `DashMap` shard guard is released before the clone is
    /// returned.
    #[must_use]
    pub fn snapshot_subscribers(&self, uri: &str) -> Vec<SubscriberHandle> {
        self.subscribers
            .get(uri)
            .map(|entry| entry.value().clone())
            .unwrap_or_default()
    }

    /// Decrement every peer cursor on `uri` by `bytes_dropped` (saturating).
    /// Call when the underlying ring buffer drops bytes from the head.
    ///
    /// The local walk runs first; the installed forwarder then mirrors the
    /// compensation onto the hexagonal cursors so both indexes move
    /// together.
    pub fn compensate_truncation(&self, uri: &str, bytes_dropped: u64) {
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
        let fwd = self.forwarder.load_full();
        if let Some(forwarder) = fwd.as_ref() {
            forwarder.forward_truncation(uri, bytes_dropped);
        }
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

    fn spawn_debouncer(&self, kind: ResourceKind, resource_id: &str) {
        let key = (kind, resource_id.to_string());
        if self.debounce_tasks.contains_key(&key) {
            return;
        }
        let waker = Arc::new(Notify::new());
        let flush_now = Arc::new(Notify::new());
        let state = self.flush_state(kind, resource_id);
        self.wakers[kind.index()].insert(resource_id.to_string(), Arc::clone(&waker));
        self.flush_now[kind.index()].insert(resource_id.to_string(), Arc::clone(&flush_now));
        let uri = format_uri(kind, resource_id);
        let debounce = Duration::from_millis(notify_debounce_ms());
        let force_flush = Duration::from_millis(force_flush_ms());
        let keepalive = Duration::from_secs(notify_keepalive_secs());
        let cooldown = Duration::from_millis(flush_now_ms());
        let channels = DebouncerChannels {
            waker,
            flush_now,
            state,
        };
        let task = tokio::spawn(debouncer_task(
            uri,
            channels,
            debounce,
            force_flush,
            keepalive,
            cooldown,
        ));
        self.debounce_tasks.insert(key, task);
    }

    fn stop_debouncer(&self, kind: ResourceKind, resource_id: &str) {
        let key = (kind, resource_id.to_string());
        if let Some((_, handle)) = self.debounce_tasks.remove(&key) {
            handle.abort();
        }
        self.wakers[kind.index()].remove(resource_id);
        self.flush_now[kind.index()].remove(resource_id);
        self.bytes_since_flush[kind.index()].remove(resource_id);
    }

    /// End the terminal resource `(kind, id)` on the legacy side.
    ///
    /// Forwards to the hexagonal registry first so its final window and
    /// lane close run, then drops every local peer subscription on the
    /// URI, stops the local debouncer and removes the local per-resource
    /// state. Idempotent.
    pub fn end_resource(&self, kind: ResourceKind, id: &str) {
        let fwd = self.forwarder.load_full();
        if let Some(forwarder) = fwd.as_ref() {
            forwarder.forward_resource_end(kind_to_port(kind), id);
        }
        let uri = format_uri(kind, id);
        let peers: Vec<String> = self.subscribers.get(&uri).map_or_else(Vec::new, |entry| {
            let mut peers: Vec<String> = entry
                .value()
                .iter()
                .map(|subscriber| subscriber.peer_id.clone())
                .collect();
            peers.sort();
            peers.dedup();
            peers
        });
        for peer in peers {
            self.unsubscribe(&peer, &uri);
        }
        self.stop_debouncer(kind, id);
        self.bytes_since_flush[kind.index()].remove(id);
        self.sequence_counters[kind.index()].remove(id);
        self.peer_progress.retain(|key, _| key.1 != uri);
    }

    /// Peer-GC tick body: prune closed legacy peers, then ask the
    /// installed forwarder to prune the hexagonal registry and close the
    /// lanes of its closed peers. Returns the total number of peers
    /// dropped.
    fn gc_via_forwarder(&self) -> usize {
        let dropped = self.sweep_peers();
        let fwd = self.forwarder.load_full();
        let lanes = fwd
            .as_ref()
            .as_ref()
            .map_or(0, |forwarder| forwarder.forward_lane_gc());
        dropped.saturating_add(lanes)
    }

    /// ADR 0006 Amendment 1 — record `bytes_added` newly produced
    /// bytes for `(kind, id)`. Forces an immediate debouncer flush
    /// when the per-resource counter crosses
    /// `SSH_NOTIFY_FLUSH_BYTES`. Disabled (`0` threshold) /
    /// no-debouncer paths return immediately.
    pub fn record_bytes(&self, kind: ResourceKind, id: &str, bytes_added: usize) {
        // Always forward to the hexagonal registry — bytes accumulate
        // there independently so `sub_open` lane stats track the
        // wire even when the legacy peer set is empty.
        let fwd = self.forwarder.load_full();
        if let Some(forwarder) = fwd.as_ref() {
            forwarder.forward_record_bytes(kind_to_port(kind), id, bytes_added);
        }
        self.maybe_flush_local(kind, id, bytes_added);
    }

    /// ADR 0012 phase 9 — byte-tail variant. Forwards the raw bytes
    /// through to the hexagonal forwarder so the production
    /// `MemoryRegistry` can drive inline-push lanes, then runs the
    /// legacy local counter for `SSH_NOTIFY_FLUSH_BYTES` debouncing
    /// exactly as `record_bytes` does.
    pub fn record_tail_bytes(&self, kind: ResourceKind, id: &str, bytes_added: &[u8]) {
        let fwd = self.forwarder.load_full();
        if let Some(forwarder) = fwd.as_ref() {
            forwarder.forward_tail_bytes(kind_to_port(kind), id, bytes_added);
        }
        self.maybe_flush_local(kind, id, bytes_added.len());
    }

    /// Shared byte-counter pipeline used by both [`Self::record_bytes`]
    /// and [`Self::record_tail_bytes`].
    fn maybe_flush_local(&self, kind: ResourceKind, id: &str, bytes_added: usize) {
        if bytes_added == 0 {
            return;
        }
        let state = self.flush_state(kind, id);
        let prev = state.add(bytes_added);
        if self.flush_bytes_threshold == 0 {
            return;
        }
        let new = prev.saturating_add(bytes_added);
        if prev < self.flush_bytes_threshold
            && new >= self.flush_bytes_threshold
            && let Some(notify) = self.flush_now[kind.index()].get(id)
        {
            notify.notify_one();
        }
    }

    /// Process-wide count of byte-threshold-triggered broadcasts.
    /// Surfaced via `sub_stats_all`.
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

    /// Override the cached byte-threshold of a freshly built registry.
    #[cfg(test)]
    pub(crate) const fn set_flush_bytes_threshold(&mut self, threshold: usize) {
        self.flush_bytes_threshold = threshold;
    }
}

impl Default for SubscriptionRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Format a URI for `(kind, id)`.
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

/// Reverse of [`format_uri`]: parse `scheme://id/suffix` back into
/// `(kind, id)`. Returns `None` for unknown schemes.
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
        _ => return None,
    };
    let id = rest.split_once('/').map_or(rest, |(id, _)| id);
    Some((kind, id.to_string()))
}

/// Global subscription registry instance.
pub static SUBSCRIPTION_REGISTRY: LazyLock<SubscriptionRegistry> =
    LazyLock::new(SubscriptionRegistry::new);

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
async fn serve_flush_now(
    uri: &str,
    channels: &DebouncerChannels,
    last_broadcast: &mut Option<Instant>,
    cooldown: Duration,
) {
    let Some(bytes) = channels.take() else {
        return;
    };
    pace(last_broadcast, cooldown).await;
    let extra = channels.state.take().1;
    SUBSCRIPTION_REGISTRY
        .byte_triggered_flushes
        .fetch_add(1, Ordering::Relaxed);
    broadcast_updated(uri, bytes.saturating_add(extra)).await;
}

/// Serve a producer wakeup after the debounce sleep; a crossing inside the
/// sleep shortens it and counts as a byte-triggered flush.
async fn serve_waker(
    uri: &str,
    channels: &DebouncerChannels,
    last_broadcast: &mut Option<Instant>,
    debounce: Duration,
    cooldown: Duration,
) {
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
        SUBSCRIPTION_REGISTRY
            .byte_triggered_flushes
            .fetch_add(1, Ordering::Relaxed);
    }
    broadcast_updated(uri, bytes.saturating_add(extra)).await;
}

/// Serve the force-flush tick: silent on a clean resource.
async fn serve_force_flush(
    uri: &str,
    channels: &DebouncerChannels,
    last_broadcast: &mut Option<Instant>,
) {
    let Some(bytes) = channels.take() else {
        return;
    };
    broadcast_updated(uri, bytes).await;
    *last_broadcast = Some(Instant::now());
}

/// Serve the keepalive tick: always broadcast, pending window or not.
async fn serve_keepalive(
    uri: &str,
    channels: &DebouncerChannels,
    last_broadcast: &mut Option<Instant>,
) {
    let (_, bytes) = channels.state.take();
    broadcast_updated(uri, bytes).await;
    *last_broadcast = Some(Instant::now());
}

/// Per-URI broadcast observation for the unit tests. Off in production so
/// the hot path keeps no extra map.
#[cfg(test)]
static DELIVERIES: LazyLock<DashMap<String, (usize, usize)>> = LazyLock::new(DashMap::new);

#[cfg(test)]
fn record_delivery(uri: &str, bytes_added: usize) {
    let mut entry = DELIVERIES.entry(uri.to_string()).or_default();
    entry.0 += 1;
    entry.1 = bytes_added;
}

#[cfg(not(test))]
const fn record_delivery(_uri: &str, _bytes_added: usize) {}

async fn debouncer_task(
    uri: String,
    channels: DebouncerChannels,
    debounce: Duration,
    force_flush: Duration,
    keepalive: Duration,
    cooldown: Duration,
) {
    let mut keepalive_tick = interval(keepalive);
    keepalive_tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    keepalive_tick.tick().await; // initial tick fires immediately — drain.
    let mut force_flush_tick = interval(force_flush);
    force_flush_tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    force_flush_tick.tick().await;
    let mut last_broadcast: Option<Instant> = None;
    loop {
        tokio::select! {
            biased;
            () = channels.flush_now.notified() => {
                serve_flush_now(&uri, &channels, &mut last_broadcast, cooldown).await;
            }
            () = channels.waker.notified() => {
                serve_waker(&uri, &channels, &mut last_broadcast, debounce, cooldown).await;
            }
            _ = force_flush_tick.tick() => {
                serve_force_flush(&uri, &channels, &mut last_broadcast).await;
            }
            _ = keepalive_tick.tick() => {
                serve_keepalive(&uri, &channels, &mut last_broadcast).await;
            }
        }
    }
}

async fn broadcast_updated(uri: &str, bytes_added: usize) {
    record_delivery(uri, bytes_added);
    let subs = SUBSCRIPTION_REGISTRY.snapshot_subscribers(uri);
    if subs.is_empty() {
        return;
    }
    for sub in subs {
        let params = ResourceUpdatedNotificationParam::new(uri.to_string());
        if let Err(err) = sub.peer.notify_resource_updated(params).await {
            debug!(
                "notify_resource_updated failed for peer {}: {err}",
                sub.peer_id
            );
        }
    }
}

/// Spawn the periodic peer-GC pump.
///
/// rmcp 3.11 does not raise a callback on peer disconnect, so the binary
/// entry points poll instead. The task exits cleanly when `cancel` is
/// triggered.
///
/// `peer_table` is the v4 [`PeerTable`] shared between the rmcp resource
/// handlers and the
/// [`crate::adapters::notifier::rmcp_peer::RmcpNotifier`]. When
/// supplied the GC pass also prunes its closed peers so the v4 side
/// table stays in sync with the legacy [`SUBSCRIPTION_REGISTRY`] ahead
/// of the runtime migration.
///
/// `capabilities` is the ADR 0012 Phase 3
/// [`CapabilityRegistry`] holding per-peer experimental client
/// capability flags (`experimental.ssh_inline_push`, ...). When supplied
/// the GC pass calls `forget_peer` for every evicted [`crate::domain::peer_id::PeerId`] so the
/// capability registry never out-lives the peer's transport.
#[must_use]
pub fn spawn_peer_gc(
    interval_secs: u64,
    cancel: CancellationToken,
    peer_table: Option<Arc<PeerTable>>,
    capabilities: Option<Arc<CapabilityRegistry>>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticker = interval(Duration::from_secs(interval_secs.max(1)));
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
        // Drain the immediate first tick so the first real scan happens
        // after the configured interval.
        ticker.tick().await;
        loop {
            tokio::select! {
                () = cancel.cancelled() => {
                    debug!("peer GC: shutdown signal received, exiting");
                    return;
                }
                _ = ticker.tick() => {
                    peer_gc_tick(peer_table.as_deref(), capabilities.as_deref());
                }
            }
        }
    })
}

/// Single peer-GC tick. Extracted from [`spawn_peer_gc`] to keep the
/// loop body under the crate-wide method-length budget.
fn peer_gc_tick(peer_table: Option<&PeerTable>, capabilities: Option<&CapabilityRegistry>) {
    let dropped = SUBSCRIPTION_REGISTRY.gc_via_forwarder();
    let table_dropped = peer_table.map_or(0, |table| {
        table.sweep_peers_with(|id| {
            if let Some(reg) = capabilities {
                let _ = reg.forget_peer(id);
            }
        })
    });
    if dropped > 0 || table_dropped > 0 {
        debug!("peer GC: dropped {dropped} legacy peers, {table_dropped} v4 peers");
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests use unwrap for brevity")]
#[allow(
    unsafe_code,
    reason = "Rust 2024 requires unsafe for env::set_var; tests serialize via ENV_TEST_MUTEX"
)]
mod tests {
    use super::*;

    #[test]
    fn next_seq_increments_monotonically() {
        let reg = SubscriptionRegistry::new();
        let a = reg.next_seq(ResourceKind::Shell, "shell-1");
        let b = reg.next_seq(ResourceKind::Shell, "shell-1");
        let c = reg.next_seq(ResourceKind::Shell, "shell-1");
        assert_eq!(a, 1);
        assert_eq!(b, 2);
        assert_eq!(c, 3);
        assert_eq!(reg.current_seq(ResourceKind::Shell, "shell-1"), 3);
    }

    #[test]
    fn next_seq_is_per_resource_independent() {
        let reg = SubscriptionRegistry::new();
        let s1 = reg.next_seq(ResourceKind::Shell, "shell-1");
        let s2 = reg.next_seq(ResourceKind::Command, "shell-1");
        assert_eq!(s1, 1);
        assert_eq!(s2, 1, "different kind should have its own counter");
    }

    #[test]
    fn current_seq_zero_when_never_allocated() {
        let reg = SubscriptionRegistry::new();
        assert_eq!(reg.current_seq(ResourceKind::Transfer, "x"), 0);
    }

    #[test]
    fn peer_progress_returns_same_arc_for_same_key() {
        let reg = SubscriptionRegistry::new();
        let a = reg.peer_progress("peer-1", "shell://abc/output");
        let b = reg.peer_progress("peer-1", "shell://abc/output");
        assert!(Arc::ptr_eq(&a, &b));
        a.byte_cursor.store(42, Ordering::Relaxed);
        assert_eq!(b.byte_cursor.load(Ordering::Relaxed), 42);
    }

    #[test]
    fn compensate_truncation_decrements_matching_uri_only() {
        let reg = SubscriptionRegistry::new();
        let p1 = reg.peer_progress("peer-1", "shell://a/output");
        let p2 = reg.peer_progress("peer-2", "shell://a/output");
        let p_other = reg.peer_progress("peer-1", "shell://b/output");
        p1.byte_cursor.store(100, Ordering::Relaxed);
        p2.byte_cursor.store(50, Ordering::Relaxed);
        p_other.byte_cursor.store(77, Ordering::Relaxed);

        reg.compensate_truncation("shell://a/output", 30);

        assert_eq!(p1.byte_cursor.load(Ordering::Relaxed), 70);
        assert_eq!(p2.byte_cursor.load(Ordering::Relaxed), 20);
        assert_eq!(p_other.byte_cursor.load(Ordering::Relaxed), 77);
    }

    #[test]
    fn compensate_truncation_saturates_at_zero() {
        let reg = SubscriptionRegistry::new();
        let p1 = reg.peer_progress("peer-1", "shell://a/output");
        p1.byte_cursor.store(10, Ordering::Relaxed);
        reg.compensate_truncation("shell://a/output", 100);
        assert_eq!(p1.byte_cursor.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn compensate_truncation_zero_dropped_is_noop() {
        let reg = SubscriptionRegistry::new();
        let p1 = reg.peer_progress("peer-1", "shell://a/output");
        p1.byte_cursor.store(10, Ordering::Relaxed);
        reg.compensate_truncation("shell://a/output", 0);
        assert_eq!(p1.byte_cursor.load(Ordering::Relaxed), 10);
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
            let parsed = parse_uri(&uri).unwrap();
            assert_eq!(parsed.0, kind);
            assert_eq!(parsed.1, "abc");
        }
    }

    #[test]
    fn parse_uri_rejects_unknown_scheme() {
        assert!(parse_uri("foo://x/output").is_none());
        assert!(parse_uri("shell-no-scheme").is_none());
    }

    #[test]
    fn poke_without_waker_is_noop() {
        let reg = SubscriptionRegistry::new();
        // Must not panic. With no subscribers there is no waker.
        reg.poke(ResourceKind::Shell, "missing");
    }

    #[test]
    fn snapshot_subscribers_empty_when_uri_unknown() {
        let reg = SubscriptionRegistry::new();
        assert!(reg.snapshot_subscribers("shell://nope/output").is_empty());
    }

    mod e15_extra {
        use crate::adapters::subscription::legacy::ResourceKind;
        use crate::adapters::subscription::legacy::SubscriptionRegistry;
        use crate::adapters::subscription::legacy::format_uri;
        use crate::adapters::subscription::legacy::parse_uri;
        use std::sync::Arc;
        use std::sync::atomic::Ordering;

        #[test]
        fn next_seq_each_kind_independent() {
            let reg = SubscriptionRegistry::new();
            assert_eq!(reg.next_seq(ResourceKind::Shell, "id"), 1);
            assert_eq!(reg.next_seq(ResourceKind::Command, "id"), 1);
            assert_eq!(reg.next_seq(ResourceKind::Transfer, "id"), 1);
            assert_eq!(reg.next_seq(ResourceKind::Session, "id"), 1);
            assert_eq!(reg.next_seq(ResourceKind::Forward, "id"), 1);
        }

        #[test]
        fn next_seq_each_id_independent() {
            let reg = SubscriptionRegistry::new();
            assert_eq!(reg.next_seq(ResourceKind::Shell, "alpha"), 1);
            assert_eq!(reg.next_seq(ResourceKind::Shell, "beta"), 1);
            assert_eq!(reg.next_seq(ResourceKind::Shell, "alpha"), 2);
        }

        #[test]
        fn current_seq_matches_after_burst_allocations() {
            let reg = SubscriptionRegistry::new();
            for _ in 0..50_usize {
                let _ = reg.next_seq(ResourceKind::Command, "burst");
            }
            assert_eq!(reg.current_seq(ResourceKind::Command, "burst"), 50);
        }

        #[test]
        fn peer_progress_returns_independent_arc_for_different_peers() {
            let reg = SubscriptionRegistry::new();
            let a = reg.peer_progress("peer-A", "shell://x/output");
            let b = reg.peer_progress("peer-B", "shell://x/output");
            assert!(!Arc::ptr_eq(&a, &b));
            a.byte_cursor.store(10, Ordering::Relaxed);
            b.byte_cursor.store(20, Ordering::Relaxed);
            assert_eq!(a.byte_cursor.load(Ordering::Relaxed), 10);
            assert_eq!(b.byte_cursor.load(Ordering::Relaxed), 20);
        }

        #[test]
        fn peer_progress_for_same_peer_different_uri_is_independent() {
            let reg = SubscriptionRegistry::new();
            let p1 = reg.peer_progress("peer-A", "shell://x/output");
            let p2 = reg.peer_progress("peer-A", "shell://y/output");
            assert!(!Arc::ptr_eq(&p1, &p2));
        }

        #[test]
        fn compensate_truncation_no_progress_does_not_panic() {
            let reg = SubscriptionRegistry::new();
            // No registered peer_progress entries — the loop body is a no-op.
            reg.compensate_truncation("shell://no-one/output", 100);
        }

        #[test]
        fn compensate_truncation_does_not_affect_unrelated_uris() {
            let reg = SubscriptionRegistry::new();
            let p1 = reg.peer_progress("peer-1", "shell://a/output");
            let p2 = reg.peer_progress("peer-1", "command://a/output");
            p1.byte_cursor.store(100, Ordering::Relaxed);
            p2.byte_cursor.store(100, Ordering::Relaxed);
            reg.compensate_truncation("shell://a/output", 30);
            assert_eq!(p1.byte_cursor.load(Ordering::Relaxed), 70);
            assert_eq!(p2.byte_cursor.load(Ordering::Relaxed), 100);
        }

        #[test]
        fn parse_uri_round_trip_for_shell_command_transfer_session_forward() {
            for kind in [
                ResourceKind::Shell,
                ResourceKind::Command,
                ResourceKind::Transfer,
                ResourceKind::Session,
                ResourceKind::Forward,
            ] {
                let uri = format_uri(kind, "abc-123");
                let (parsed_kind, parsed_id) = parse_uri(&uri).expect("round trip must succeed");
                assert_eq!(parsed_kind, kind);
                assert_eq!(parsed_id, "abc-123");
            }
        }

        #[test]
        fn parse_uri_handles_id_with_no_suffix() {
            // `shell://abc` — no trailing `/output`; the parser still accepts
            // and returns just the id portion.
            let parsed = parse_uri("shell://abc");
            assert!(parsed.is_some());
            let (kind, id) = parsed.expect("parse_uri should succeed");
            assert_eq!(kind, ResourceKind::Shell);
            assert_eq!(id, "abc");
        }

        #[test]
        fn parse_uri_returns_none_when_separator_missing() {
            assert!(parse_uri("not-a-uri").is_none());
            assert!(parse_uri("").is_none());
            assert!(parse_uri("scheme:no-double-slash").is_none());
        }

        #[test]
        fn snapshot_subscribers_returns_empty_clone_for_unknown_uri() {
            let reg = SubscriptionRegistry::new();
            let snap = reg.snapshot_subscribers("shell://does-not-exist/output");
            assert!(snap.is_empty());
        }

        #[test]
        fn poke_with_no_subscribers_is_silent_noop() {
            let reg = SubscriptionRegistry::new();
            // Should not panic and should not allocate a waker.
            reg.poke(ResourceKind::Forward, "id");
            // Confirm: still no waker registered for that key.
            assert!(
                reg.wakers[ResourceKind::Forward.index()]
                    .get("id")
                    .is_none()
            );
        }
    }

    /// Dirty-gate, cooldown and keepalive acceptance tests.
    mod pacing {
        use crate::adapters::subscription::legacy::DELIVERIES;
        use crate::adapters::subscription::legacy::FlushState;
        use crate::adapters::subscription::legacy::ResourceKind;
        use crate::adapters::subscription::legacy::SubscriptionRegistry;
        use crate::adapters::subscription::legacy::format_uri;
        use std::sync::Arc;
        use std::time::Duration;
        use tokio::sync::Notify;

        fn spawn(
            reg: &SubscriptionRegistry,
            id: &str,
            cfg: (u64, u64, u64, u64),
        ) -> Arc<FlushState> {
            let (debounce_ms, force_flush_ms, keepalive_s, cooldown_ms) = cfg;
            let state = Arc::new(FlushState::new());
            let waker = Arc::new(Notify::new());
            let flush_now = Arc::new(Notify::new());
            reg.wakers[ResourceKind::Shell.index()].insert(id.to_string(), Arc::clone(&waker));
            reg.flush_now[ResourceKind::Shell.index()]
                .insert(id.to_string(), Arc::clone(&flush_now));
            reg.bytes_since_flush[ResourceKind::Shell.index()]
                .insert(id.to_string(), Arc::clone(&state));
            let channels = super::DebouncerChannels {
                waker,
                flush_now,
                state: Arc::clone(&state),
            };
            tokio::spawn(super::debouncer_task(
                format_uri(ResourceKind::Shell, id),
                channels,
                Duration::from_millis(debounce_ms),
                Duration::from_millis(force_flush_ms),
                Duration::from_secs(keepalive_s),
                Duration::from_millis(cooldown_ms),
            ));
            state
        }

        fn registry_with(threshold: usize) -> SubscriptionRegistry {
            let mut reg = SubscriptionRegistry::new();
            reg.set_flush_bytes_threshold(threshold);
            reg
        }

        fn delivery_count(uri: &str) -> usize {
            DELIVERIES.get(uri).map_or(0, |entry| entry.0)
        }

        fn last_delivery_bytes(uri: &str) -> Option<usize> {
            DELIVERIES.get(uri).map(|entry| entry.1)
        }

        async fn wait_for_count(uri: &str, wanted: usize) {
            let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
            loop {
                if delivery_count(uri) >= wanted {
                    return;
                }
                assert!(
                    tokio::time::Instant::now() < deadline,
                    "timed out waiting for {wanted} notification(s)"
                );
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        }

        #[tokio::test(flavor = "current_thread")]
        async fn waker_flush_with_no_pending_bytes_is_silent() {
            let reg = SubscriptionRegistry::new();
            let uri = format_uri(ResourceKind::Shell, "legacy-waker-clean");
            spawn(&reg, "legacy-waker-clean", (20, 60_000, 30, 0));
            let payload = reg.flush_bytes_threshold().max(1);
            reg.poke(ResourceKind::Shell, "legacy-waker-clean");
            reg.record_bytes(ResourceKind::Shell, "legacy-waker-clean", payload);
            wait_for_count(&uri, 1).await;
            tokio::time::sleep(Duration::from_millis(150)).await;
            assert_eq!(delivery_count(&uri), 1);
        }

        #[tokio::test(flavor = "current_thread")]
        async fn zero_byte_poke_delivers_once() {
            let reg = SubscriptionRegistry::new();
            let uri = format_uri(ResourceKind::Shell, "legacy-poke-zero");
            spawn(&reg, "legacy-poke-zero", (20, 60_000, 30, 0));
            reg.poke(ResourceKind::Shell, "legacy-poke-zero");
            wait_for_count(&uri, 1).await;
            tokio::time::sleep(Duration::from_millis(150)).await;
            assert_eq!(delivery_count(&uri), 1);
            assert_eq!(last_delivery_bytes(&uri), Some(0));
        }

        #[tokio::test(flavor = "current_thread")]
        async fn stale_poke_permit_after_a_broadcast_is_silent() {
            let reg = SubscriptionRegistry::new();
            let uri = format_uri(ResourceKind::Shell, "legacy-poke-stale");
            spawn(&reg, "legacy-poke-stale", (20, 60_000, 30, 0));
            reg.poke(ResourceKind::Shell, "legacy-poke-stale");
            reg.poke(ResourceKind::Shell, "legacy-poke-stale");
            wait_for_count(&uri, 1).await;
            tokio::time::sleep(Duration::from_millis(150)).await;
            assert_eq!(delivery_count(&uri), 1);
        }

        #[tokio::test(flavor = "current_thread")]
        async fn threshold_crossing_during_debounce_yields_one_notification() {
            let reg = SubscriptionRegistry::new();
            let uri = format_uri(ResourceKind::Shell, "legacy-crossing");
            spawn(&reg, "legacy-crossing", (20, 60_000, 30, 0));
            let payload = reg.flush_bytes_threshold().max(1);
            reg.record_bytes(ResourceKind::Shell, "legacy-crossing", payload);
            reg.poke(ResourceKind::Shell, "legacy-crossing");
            wait_for_count(&uri, 1).await;
            tokio::time::sleep(Duration::from_millis(150)).await;
            assert_eq!(delivery_count(&uri), 1);
        }

        #[tokio::test(flavor = "current_thread")]
        async fn zero_threshold_still_delivers_pending_bytes() {
            let reg = registry_with(0);
            let uri = format_uri(ResourceKind::Shell, "legacy-zero-threshold");
            spawn(&reg, "legacy-zero-threshold", (20, 60_000, 30, 0));
            reg.record_bytes(ResourceKind::Shell, "legacy-zero-threshold", 64);
            reg.poke(ResourceKind::Shell, "legacy-zero-threshold");
            wait_for_count(&uri, 1).await;
            assert_eq!(last_delivery_bytes(&uri), Some(64));
            tokio::time::sleep(Duration::from_millis(150)).await;
            assert_eq!(delivery_count(&uri), 1);
        }

        #[tokio::test(flavor = "current_thread")]
        async fn force_flush_with_no_pending_bytes_is_silent() {
            let reg = SubscriptionRegistry::new();
            let uri = format_uri(ResourceKind::Shell, "legacy-force-clean");
            spawn(&reg, "legacy-force-clean", (60_000, 50, 30, 0));
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert_eq!(delivery_count(&uri), 0);
        }

        #[tokio::test(flavor = "current_thread")]
        async fn force_flush_delivers_pending_bytes() {
            let reg = SubscriptionRegistry::new();
            let uri = format_uri(ResourceKind::Shell, "legacy-force-pending");
            spawn(&reg, "legacy-force-pending", (60_000, 50, 30, 0));
            reg.record_bytes(ResourceKind::Shell, "legacy-force-pending", 16);
            wait_for_count(&uri, 1).await;
            assert_eq!(last_delivery_bytes(&uri), Some(16));
            tokio::time::sleep(Duration::from_millis(150)).await;
            assert_eq!(delivery_count(&uri), 1);
        }

        #[tokio::test(flavor = "current_thread")]
        async fn force_flush_delivers_a_zero_threshold_write() {
            let reg = registry_with(0);
            let uri = format_uri(ResourceKind::Shell, "legacy-force-zero");
            spawn(&reg, "legacy-force-zero", (60_000, 50, 30, 0));
            reg.record_bytes(ResourceKind::Shell, "legacy-force-zero", 32);
            wait_for_count(&uri, 1).await;
            assert_eq!(last_delivery_bytes(&uri), Some(32));
        }

        #[tokio::test(flavor = "current_thread")]
        async fn keepalive_fires_on_an_idle_resource() {
            let reg = SubscriptionRegistry::new();
            let uri = format_uri(ResourceKind::Shell, "legacy-keepalive-idle");
            spawn(&reg, "legacy-keepalive-idle", (60_000, 60_000, 1, 0));
            wait_for_count(&uri, 1).await;
            tokio::time::sleep(Duration::from_millis(100)).await;
            assert_eq!(reg.byte_flush_total(), 0);
        }

        #[tokio::test(flavor = "current_thread")]
        async fn keepalive_clears_a_pending_window() {
            let reg = SubscriptionRegistry::new();
            let uri = format_uri(ResourceKind::Shell, "legacy-keepalive-clears");
            spawn(&reg, "legacy-keepalive-clears", (60_000, 60_000, 1, 0));
            reg.record_bytes(ResourceKind::Shell, "legacy-keepalive-clears", 16);
            wait_for_count(&uri, 1).await;
            assert_eq!(last_delivery_bytes(&uri), Some(16));
            tokio::time::sleep(Duration::from_millis(1_200)).await;
            assert_eq!(
                last_delivery_bytes(&uri),
                Some(0),
                "the keepalive cleared the window"
            );
        }

        #[tokio::test(flavor = "current_thread")]
        async fn flush_now_is_rate_limited_to_the_cooldown() {
            let reg = registry_with(65_536);
            let uri = format_uri(ResourceKind::Shell, "legacy-cooldown");
            spawn(&reg, "legacy-cooldown", (60_000, 60_000, 30, 60));
            let deadline = tokio::time::Instant::now() + Duration::from_millis(200);
            let mut pushes = 0_usize;
            while tokio::time::Instant::now() < deadline {
                reg.record_bytes(ResourceKind::Shell, "legacy-cooldown", 65_536);
                pushes += 1;
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
            tokio::time::sleep(Duration::from_millis(120)).await;
            let delivered = delivery_count(&uri);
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

        #[tokio::test(flavor = "current_thread")]
        async fn bytes_recorded_during_cooldown_are_delivered_at_the_end() {
            let reg = registry_with(1_024);
            let uri = format_uri(ResourceKind::Shell, "legacy-cooldown-bytes");
            spawn(&reg, "legacy-cooldown-bytes", (60_000, 60_000, 30, 100));
            reg.record_bytes(ResourceKind::Shell, "legacy-cooldown-bytes", 1_024);
            reg.record_bytes(ResourceKind::Shell, "legacy-cooldown-bytes", 2_048);
            wait_for_count(&uri, 1).await;
            assert_eq!(last_delivery_bytes(&uri), Some(3_072));
        }

        #[tokio::test(flavor = "current_thread")]
        async fn flush_now_with_a_stale_permit_is_silent() {
            let reg = registry_with(1_024);
            let uri = format_uri(ResourceKind::Shell, "legacy-cooldown-stale");
            spawn(&reg, "legacy-cooldown-stale", (60_000, 60_000, 30, 100));
            reg.record_bytes(ResourceKind::Shell, "legacy-cooldown-stale", 1_024);
            reg.record_bytes(ResourceKind::Shell, "legacy-cooldown-stale", 1_024);
            wait_for_count(&uri, 1).await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert_eq!(delivery_count(&uri), 1);
        }
    }

    /// Peer-GC tick: closed-peer lanes close and the hexagonal registry is
    /// pruned.
    mod gc {
        use crate::adapters::id_generator::uuid::UuidIds;
        use crate::adapters::subscription::fake::StubNotifier;
        use crate::adapters::subscription::lane_bridge::LaneFanoutBridge;
        use crate::adapters::subscription::lane_bridge::install_lane_lifetime;
        use crate::adapters::subscription::legacy::PortResourceKind;
        use crate::adapters::subscription::legacy::SubscriptionRegistry;
        use crate::adapters::subscription::memory_registry::MemoryRegistry;
        use crate::adapters::subscription::subscriber_lane::SubscriberLaneAdapter;
        use crate::domain::filter_rule::FilterRule;
        use crate::domain::lag_policy::LagPolicy;
        use crate::domain::peer_id::PeerId;
        use crate::domain::subscription::SubId;
        use crate::domain::subscription_lifetime::SubscriptionLifetime;
        use crate::ports::lane_policy::LanePolicy;
        use crate::ports::local_subscriber_lane_async::SubscriberLaneAsync;
        use crate::ports::notifier::DebouncerActivator;
        use crate::ports::notifier::LaneNotifierBridge;
        use crate::ports::notifier::PeerHandle;
        use crate::ports::notifier::ProducerForwarder;
        use crate::ports::subscriber_registry::SubscriberRegistryPort;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

        #[derive(Debug)]
        struct StubPeer {
            id: PeerId,
            closed: AtomicBool,
        }

        impl StubPeer {
            fn new(id: &str) -> Arc<Self> {
                Arc::new(Self {
                    id: PeerId::new(id.to_string()),
                    closed: AtomicBool::new(false),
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

        #[derive(Debug, Default)]
        struct RecordingForwarder {
            gc_calls: AtomicUsize,
        }

        impl ProducerForwarder for RecordingForwarder {
            fn forward_poke(&self, _kind: PortResourceKind, _id: &str) {}

            fn forward_record_bytes(&self, _kind: PortResourceKind, _id: &str, _bytes: usize) {}

            fn forward_lane_gc(&self) -> usize {
                self.gc_calls.fetch_add(1, Ordering::Relaxed);
                0
            }
        }

        fn policy(peer: Arc<dyn PeerHandle>) -> LanePolicy {
            LanePolicy {
                lag_policy: LagPolicy::Snapshot,
                lifetime: SubscriptionLifetime::Manual,
                filter: FilterRule::None,
                buffer_size: 16,
                peer: Some(peer),
            }
        }

        async fn wait_gone(lanes: &SubscriberLaneAdapter<UuidIds>, sub_id: &SubId) {
            let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(2);
            while lanes.lane_by_id(sub_id).is_some() {
                assert!(
                    tokio::time::Instant::now() < deadline,
                    "the closed-peer lane was not reaped"
                );
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }

        #[test]
        fn gc_calls_the_hexagonal_registry_sync() {
            gc_calls_the_hexagonal_registry();
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn gc_calls_the_hexagonal_registry() {
            let legacy = SubscriptionRegistry::new();
            let forwarder = Arc::new(RecordingForwarder::default());
            legacy.install_forwarder(Arc::clone(&forwarder) as Arc<dyn ProducerForwarder>);
            let _ = legacy.gc_via_forwarder();
            assert_eq!(forwarder.gc_calls.load(Ordering::Relaxed), 1);
        }

        #[test]
        fn gc_closes_lanes_of_closed_peers_sync() {
            gc_closes_lanes_of_closed_peers();
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn gc_closes_lanes_of_closed_peers() {
            let notifier = Arc::new(StubNotifier);
            let hex = MemoryRegistry::new(Arc::clone(&notifier));
            let lanes = SubscriberLaneAdapter::new(Arc::new(UuidIds), 16, 16, 64);
            hex.install_lane_bridge(LaneFanoutBridge::with_inline_max(
                Arc::clone(&lanes),
                Arc::clone(&notifier),
                1024,
            ));
            install_lane_lifetime(&hex, &lanes, |_| {});
            let legacy = SubscriptionRegistry::new();
            legacy.install_forwarder(Arc::clone(&hex) as Arc<dyn ProducerForwarder>);

            let dead = StubPeer::new("peer-dead");
            let live = StubPeer::new("peer-live");
            let dead_uri = "shell://gc-dead/output".to_string();
            let live_uri = "shell://gc-live/output".to_string();
            let dead_sub = lanes
                .open_lane(
                    dead_uri.clone(),
                    PortResourceKind::Shell,
                    "gc-dead".to_string(),
                    policy(Arc::clone(&dead) as Arc<dyn PeerHandle>),
                )
                .await
                .expect("dead lane opens");
            DebouncerActivator::ensure_for_uri(hex.as_ref(), &dead_uri);
            let live_sub = lanes
                .open_lane(
                    live_uri.clone(),
                    PortResourceKind::Shell,
                    "gc-live".to_string(),
                    policy(Arc::clone(&live) as Arc<dyn PeerHandle>),
                )
                .await
                .expect("live lane opens");
            DebouncerActivator::ensure_for_uri(hex.as_ref(), &live_uri);

            dead.close();
            let _ = legacy.gc_via_forwarder();
            wait_gone(&lanes, &dead_sub).await;

            assert!(lanes.lane_by_id(&dead_sub).is_none(), "closed lane stays");
            assert!(lanes.lane_by_id(&live_sub).is_some(), "live lane is kept");
            assert!(
                !hex.has_debouncer(PortResourceKind::Shell, "gc-dead"),
                "closed resource keeps its debouncer"
            );
            assert_eq!(hex.subscribers_for_uri(&dead_uri), 0);
            assert_eq!(hex.peer_progress_len(), 0, "peer cursor left");
            assert_eq!(hex.sub_progress_len(), 0, "sub cursor left");
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn gc_preserves_live_peer_lane_on_shared_uri() {
            let notifier = Arc::new(StubNotifier);
            let hex = MemoryRegistry::new(Arc::clone(&notifier));
            let lanes = SubscriberLaneAdapter::new(Arc::new(UuidIds), 16, 16, 64);
            let bridge =
                LaneFanoutBridge::with_inline_max(Arc::clone(&lanes), Arc::clone(&notifier), 1024);
            hex.install_lane_bridge(Arc::clone(&bridge) as Arc<dyn LaneNotifierBridge>);
            install_lane_lifetime(&hex, &lanes, |_| {});
            let legacy = SubscriptionRegistry::new();
            legacy.install_forwarder(Arc::clone(&hex) as Arc<dyn ProducerForwarder>);
            let uri = "shell://gc-shared/output".to_string();

            let dead = StubPeer::new("peer-shared-dead");
            let live = StubPeer::new("peer-shared-live");
            let dead_sub = lanes
                .open_lane(
                    uri.clone(),
                    PortResourceKind::Shell,
                    "gc-shared".to_string(),
                    policy(Arc::clone(&dead) as Arc<dyn PeerHandle>),
                )
                .await
                .expect("dead lane opens");
            let live_sub = lanes
                .open_lane(
                    uri.clone(),
                    PortResourceKind::Shell,
                    "gc-shared".to_string(),
                    policy(Arc::clone(&live) as Arc<dyn PeerHandle>),
                )
                .await
                .expect("live lane opens");
            DebouncerActivator::ensure_for_uri(hex.as_ref(), &uri);
            let seq = hex.next_seq(PortResourceKind::Shell, "gc-shared");

            dead.close();
            // Synchronous bridge call: no runtime requirement.
            let uris = bridge.gc_closed_lanes();
            assert_eq!(uris, vec![uri.clone()]);
            let _ = legacy.gc_via_forwarder();

            assert!(lanes.lane_by_id(&dead_sub).is_none(), "closed lane stays");
            assert!(
                lanes.lane_by_id(&live_sub).is_some(),
                "the live peer's lane must survive"
            );
            assert!(
                hex.has_debouncer(PortResourceKind::Shell, "gc-shared"),
                "the live resource keeps its debouncer"
            );
            assert_eq!(
                hex.current_seq(PortResourceKind::Shell, "gc-shared"),
                seq,
                "the live resource keeps its sequence counter"
            );
        }
    }

    /// Head-truncation compensation reaches the hexagonal registry.
    mod compensation {
        use crate::adapters::subscription::fake::StubNotifier;
        use crate::adapters::subscription::legacy::SubscriptionRegistry;
        use crate::adapters::subscription::memory_registry::MemoryRegistry;
        use crate::domain::peer_id::PeerId;
        use crate::ports::notifier::ProducerForwarder;
        use crate::ports::subscriber_registry::SubscriberRegistryPort;
        use std::sync::Arc;

        #[test]
        fn compensate_truncation_reaches_the_hexagonal_cursor_sync() {
            compensate_truncation_reaches_the_hexagonal_cursor();
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn compensate_truncation_reaches_the_hexagonal_cursor() {
            let notifier = Arc::new(StubNotifier);
            let hex = MemoryRegistry::new(Arc::clone(&notifier));
            let legacy = SubscriptionRegistry::new();
            legacy.install_forwarder(Arc::clone(&hex) as Arc<dyn ProducerForwarder>);
            let peer = PeerId::new("peer-hex-compensate".to_string());
            let uri = "shell://hex-compensate/output";
            let _ = hex.advance_peer_cursor(&peer, uri, 100);

            legacy.compensate_truncation(uri, 30);

            assert_eq!(hex.peer_byte_cursor(&peer, uri), 70);
        }
    }
}
