//! Lane-fanout bridge for the legacy broadcast pipeline.
//!
//! Wakes up `sub_open`-created lanes from the URI broadcast path
//! so stdio/HTTP transports get `notifications/resources/updated`
//! push delivery without a dedicated channel-mux drain task.
//! Composition root constructs one [`LaneFanoutBridge`] holding the
//! shared [`SubscriberLaneAdapter`] and the production
//! [`NotifierPort`], then installs it on the [`MemoryRegistry`] via
//! `install_lane_bridge`. Producer-side [`crate::adapters::subscription::memory_registry::MemoryRegistry::broadcast`]
//! calls the bridge before the legacy peer fanout, fanning each push
//! out to every lane bound to the URI and incrementing per-lane
//! atomics.
//!
//! ADR 0012 phase 4 layers an inline-push branch on top: when a lane
//! has flipped its `inline_push` gate to `true`, the bridge composes
//! an `InlinePayload` from the bytes-added window, splits it on the
//! `inline_max_bytes` cap, and ships one `notifications/ssh/output`
//! per fragment INSTEAD of the legacy `notifications/resources/updated`.
//! Opt-out lanes keep the legacy fan-out byte-identical.

use crate::adapters::config::internal::{
    DEFAULT_INLINE_PUSH_COALESCE_MS, inline_coalesce_ms, inline_notify_cap,
};
use crate::adapters::id_generator::uuid::UuidIds;
use crate::adapters::subscription::memory_registry::MemoryRegistry;
use crate::adapters::subscription::subscriber_lane::LaneState;
use crate::adapters::subscription::subscriber_lane::SubscriberLaneAdapter;
use crate::domain::inline_payload::InlinePayload;
use crate::domain::subscription::SubId;
use crate::ports::id_generator::IdGeneratorPort;
use crate::ports::local_subscriber_lane_async::SubscriberLaneAsync;
use crate::ports::notifier::LaneNotifierBridge;
use crate::ports::notifier::NotifierPort;
use crate::ports::notifier::PeerHandle;
use crate::ports::subscriber_lane::SubscriberLanePort;
use bytes::Bytes;
use dashmap::DashMap;
use dashmap::mapref::entry::Entry;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TrySendError;
use tokio::time::sleep;
use tokio::time::timeout;
use tracing::debug;

/// Default per-notification byte ceiling for inline-push fragments.
///
/// Mirrors the ADR 0012 negotiated default. Phase 9 will plumb the
/// `SSH_INLINE_PUSH_MAX_BYTES_PER_NOTIFY` env var through composition;
/// phase 4 ships the constant only.
pub const DEFAULT_INLINE_MAX_BYTES: usize = 32 * 1024;

/// Bounded capacity of the per-URI inline-dispatch channel.
///
/// ADR 0012 phase 9 (BUG #6 fix): the single ordered consumer drains
/// this channel FIFO. The bound is what turns a fast-producer /
/// slow-peer pairing into backpressure (drop-newest per the lane
/// `LagPolicy`) instead of unbounded in-flight task/memory growth.
const INLINE_DISPATCH_CHANNEL_CAP: usize = 1024;

/// Idle interval after which an inline consumer re-checks whether its
/// URI still has live lanes. A consumer parked on an empty channel with
/// no remaining lanes reaps itself and exits, bounding teardown latency
/// so short-lived resource URIs do not accumulate parked tasks.
const INLINE_CONSUMER_IDLE_CHECK: Duration = Duration::from_secs(30);

/// Per-URI ordered send side, keyed by canonical URI. Each entry is
/// drained by exactly one long-lived consumer task spawned on first
/// inline dispatch for that URI.
///
/// The channel carries the raw producer window. `seq` and `cursor_after`
/// are minted by the consumer at flush time, so a burst inside one
/// coalescing window ships as one numbered run instead of one run per
/// producer write.
type InlineChannels = DashMap<String, mpsc::Sender<Bytes>>;

/// Concrete [`LaneNotifierBridge`] implementation.
///
/// Generic over the id generator and the notifier adapter so the
/// production wiring stays free of `Box<dyn Trait>` for the hot path.
pub struct LaneFanoutBridge<I, N>
where
    I: IdGeneratorPort,
    N: NotifierPort + Send + Sync + 'static,
{
    lanes: Arc<SubscriberLaneAdapter<I>>,
    notifier: Arc<N>,
    /// Per-notification byte ceiling enforced by `InlinePayload::split`
    /// when an opt-in lane composes an inline payload. Plumbed in from
    /// composition; phase 9 wires the env var.
    inline_max_bytes: usize,
    /// Coalescing window of the per-URI consumer. `0` ships one
    /// notification per producer write.
    coalesce_ms: u64,
    /// BUG #6 fix: per-URI ordered inline-dispatch channels. Producers
    /// push byte windows here; one consumer per URI drains FIFO so
    /// delivery order matches producer order and the bounded channel
    /// applies backpressure instead of spawning an unbounded number of
    /// racing send tasks. `Arc` so the spawned consumer can hold a
    /// handle to reap its own entry on teardown.
    inline_channels: Arc<InlineChannels>,
}

impl<I, N> fmt::Debug for LaneFanoutBridge<I, N>
where
    I: IdGeneratorPort,
    N: NotifierPort + Send + Sync + 'static,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LaneFanoutBridge")
            .field("inline_max_bytes", &self.inline_max_bytes)
            .field("coalesce_ms", &self.coalesce_ms)
            .field("inline_channels", &self.inline_channels.len())
            .finish_non_exhaustive()
    }
}

impl<I, N> LaneFanoutBridge<I, N>
where
    I: IdGeneratorPort,
    N: NotifierPort + Send + Sync + 'static,
{
    /// Construct a bridge with the default inline cap
    /// [`DEFAULT_INLINE_MAX_BYTES`] and coalescing window. Kept as a
    /// convenience for fakes and tests that do not want to touch env
    /// vars; the production composition root calls [`Self::from_env`]
    /// instead.
    #[must_use]
    pub fn new(lanes: Arc<SubscriberLaneAdapter<I>>, notifier: Arc<N>) -> Arc<Self> {
        Self::with_inline_max(lanes, notifier, DEFAULT_INLINE_MAX_BYTES)
    }

    /// Construct a bridge resolving the inline cap and the coalescing
    /// window from the env vars `SSH_INLINE_PUSH_MAX_BYTES_PER_NOTIFY`
    /// and `SSH_INLINE_PUSH_COALESCE_MS`. ADR 0012 phase 9 production
    /// entrypoint.
    #[must_use]
    pub fn from_env(lanes: Arc<SubscriberLaneAdapter<I>>, notifier: Arc<N>) -> Arc<Self> {
        Self::with_inline_limits(lanes, notifier, inline_notify_cap(), inline_coalesce_ms())
    }

    /// Construct a bridge with an explicit inline-payload byte cap and
    /// the default coalescing window. `0` is treated as "no split" by
    /// `InlinePayload::split`.
    #[must_use]
    pub fn with_inline_max(
        lanes: Arc<SubscriberLaneAdapter<I>>,
        notifier: Arc<N>,
        inline_max_bytes: usize,
    ) -> Arc<Self> {
        Self::with_inline_limits(
            lanes,
            notifier,
            inline_max_bytes,
            DEFAULT_INLINE_PUSH_COALESCE_MS,
        )
    }

    /// Construct a bridge with an explicit inline-payload byte cap and
    /// coalescing window.
    #[must_use]
    pub fn with_inline_limits(
        lanes: Arc<SubscriberLaneAdapter<I>>,
        notifier: Arc<N>,
        inline_max_bytes: usize,
        coalesce_ms: u64,
    ) -> Arc<Self> {
        Arc::new(Self {
            lanes,
            notifier,
            inline_max_bytes,
            coalesce_ms,
            inline_channels: Arc::new(DashMap::new()),
        })
    }

    /// Replace the coalescing window. `0` ships one notification per
    /// producer write.
    #[must_use]
    pub fn with_coalesce_ms(self, coalesce_ms: u64) -> Self {
        Self {
            coalesce_ms,
            ..self
        }
    }

    /// Compose an inline payload for `lane` from `bytes_added`.
    ///
    /// Returns `None` when the lane has not opted in or when the
    /// window is empty. Pure data composition: no `.await`, no locks,
    /// no shard guards held. The `Acquire` load on `inline_push`
    /// pairs with the `Release` store in `LaneState::inline_push`.
    ///
    /// ADR 0012 phase 5 (D1 fix) -- cursor source is the lane's
    /// existing `cursor` byte-anchor atomic, advanced atomically here
    /// via `fetch_add(len, Release)`. Both the legacy
    /// `notifications/resources/updated` path and the inline path read
    /// the post-add value, so pull-mode and inline-mode hosts converge
    /// on the same byte cursor. The bumped cursor value is also
    /// available to `record_notify` via the existing atomic state.
    fn compose_inline_payload(
        lane: &LaneState,
        uri: &str,
        bytes_added: &[u8],
        inline_max_bytes: usize,
    ) -> Vec<InlinePayload> {
        if !lane.inline_push.load(Ordering::Acquire) {
            return Vec::new();
        }
        if bytes_added.is_empty() {
            return Vec::new();
        }
        let len = u64::try_from(bytes_added.len()).unwrap_or(u64::MAX);
        let prev = lane.cursor.fetch_add(len, Ordering::Release);
        let cursor_after = prev.saturating_add(len);
        // BUG #4 fix -- split FIRST (with a placeholder base seq), then
        // reserve EXACTLY `fragments.len()` seq slots and renumber. The
        // UTF-8 back-walk can yield more fragments than a
        // `div_ceil(len, max)` estimate, so the count must come from the
        // real split; a single `fetch_add(1)` would let a trailing
        // fragment reuse the next write's seq.
        let placeholder = InlinePayload::new(
            lane.sub_id.clone(),
            uri.to_string(),
            0,
            cursor_after,
            bytes_added.to_vec(),
            false,
        );
        let mut fragments = placeholder.split(inline_max_bytes, is_text_uri(uri));
        let reserve = u64::try_from(fragments.len()).unwrap_or(u64::MAX);
        let base = lane.inline_seq.fetch_add(reserve, Ordering::Release);
        for (offset, fragment) in fragments.iter_mut().enumerate() {
            fragment.seq = base.saturating_add(u64::try_from(offset).unwrap_or(u64::MAX));
        }
        fragments
    }

    /// Inline-aware fan-out driven directly by tests with real byte
    /// slices. The debouncer leg uses [`Self::notify_legacy_window`]
    /// instead, which skips the inline composition.
    ///
    /// ADR 0012 phase 5 (D3 fix) -- legacy fan-out always fires on
    /// the existing debouncer cadence. When the lane opted in AND
    /// composed a payload, inline notifications fire IN ADDITION,
    /// never as a replacement.
    pub async fn notify_all_bytes(&self, uri: &str, bytes_added: &[u8]) {
        let lanes = self.lanes.lanes_for_uri(uri);
        for lane in lanes {
            self.notify_one_lane(&lane, uri, bytes_added).await;
        }
    }

    /// ADR 0012 phase 9 — inline-only producer hook. Fans out the
    /// real byte tail to every opt-in inline lane bound to `uri`
    /// WITHOUT firing the legacy `resources/updated` notification.
    /// The legacy fan-out still rides the debouncer-driven
    /// [`Self::notify_legacy_window`], so opt-out subscribers continue
    /// to see byte-identical traffic.
    pub async fn notify_inline_bytes(&self, uri: &str, bytes_added: &[u8]) {
        if bytes_added.is_empty() {
            return;
        }
        let lanes = self.lanes.lanes_for_uri(uri);
        for lane in lanes {
            self.notify_one_inline(&lane, uri, bytes_added).await;
        }
    }

    /// Legacy fan-out for one debouncer tick.
    ///
    /// The real byte tail already rode the synchronous inline hook, so
    /// this delivers only `notifications/resources/updated`; the
    /// delivered byte count still advances the lane `bytes_sent` counter.
    async fn notify_legacy_window(&self, uri: &str, bytes_added: usize) {
        let lanes = self.lanes.lanes_for_uri(uri);
        for lane in lanes {
            if lane.paused.load(Ordering::Acquire) {
                continue;
            }
            let Some(peer) = lane.peer().map(Arc::clone) else {
                continue;
            };
            self.ship_legacy_notify(&lane, peer, uri, bytes_added).await;
        }
    }

    async fn notify_one_lane(&self, lane: &LaneState, uri: &str, bytes_added: &[u8]) {
        let Some(peer) = lane.peer().map(Arc::clone) else {
            return;
        };
        // Compose even while paused so `seq` and the absolute byte cursor
        // keep advancing; the fragments are dropped and the resume use case
        // sends the catch-up notification.
        let fragments = Self::compose_inline_payload(lane, uri, bytes_added, self.inline_max_bytes);
        if lane.paused.load(Ordering::Acquire) {
            return;
        }
        if !fragments.is_empty() {
            Self::ship_inline_fragments(&self.notifier, lane, Arc::clone(&peer), fragments).await;
        }
        self.ship_legacy_notify(lane, peer, uri, bytes_added.len())
            .await;
    }

    async fn notify_one_inline(&self, lane: &LaneState, uri: &str, bytes_added: &[u8]) {
        let Some(peer) = lane.peer().map(Arc::clone) else {
            return;
        };
        let fragments = Self::compose_inline_payload(lane, uri, bytes_added, self.inline_max_bytes);
        if lane.paused.load(Ordering::Acquire) || fragments.is_empty() {
            return;
        }
        Self::ship_inline_fragments(&self.notifier, lane, peer, fragments).await;
    }

    async fn ship_inline_fragments(
        notifier: &Arc<N>,
        lane: &LaneState,
        peer: Arc<dyn PeerHandle>,
        fragments: Vec<InlinePayload>,
    ) {
        let peer_id = peer.id();
        for fragment in fragments {
            let frag_len = fragment.bytes.len();
            let peer_for_frag = Arc::clone(&peer);
            if let Err(err) = notifier.notify_ssh_output(peer_for_frag, fragment).await {
                debug!("lane inline notify failed for peer {peer_id}: {err}");
                return;
            }
            // ADR 0012 phase 5 D2 fix -- separate counters from the
            // legacy `events_sent` / `bytes_sent` so `sub_stats` can
            // differentiate the two delivery legs. Relaxed: no
            // happens-before with any reader.
            lane.inline_events_sent.fetch_add(1, Ordering::Relaxed);
            let frag_bytes = u64::try_from(frag_len).unwrap_or(u64::MAX);
            lane.inline_bytes_sent
                .fetch_add(frag_bytes, Ordering::Relaxed);
        }
    }

    async fn ship_legacy_notify(
        &self,
        lane: &LaneState,
        peer: Arc<dyn PeerHandle>,
        uri: &str,
        bytes_added: usize,
    ) {
        let peer_id = peer.id();
        if let Err(err) = self.notifier.notify_resource_updated(peer, uri).await {
            debug!("lane peer notify failed for peer {peer_id}: {err}");
            return;
        }
        lane.record_notify(bytes_added);
    }
}

/// BUG #6 fix — ordered inline-dispatch delivery.
///
/// The producer hook copies the byte window once and hands it to a
/// single per-URI FIFO consumer. Because same-URI producer writes arrive
/// sequentially from one resource reader task, pushing into the per-URI
/// channel in that order and draining it with one consumer makes
/// delivery order equal producer order. The consumer coalesces the
/// windows that land inside the configured coalescing period before it
/// mints `seq`/`cursor_after`, so a burst becomes one numbered run
/// instead of one run per write. The bounded channel turns a slow peer
/// into backpressure rather than unbounded in-flight tasks.
///
/// These methods spawn a task that captures `Arc<SubscriberLaneAdapter>`,
/// so they require the stronger `I: Send + Sync + 'static` bound that the
/// [`LaneNotifierBridge`] impl already carries.
impl<I, N> LaneFanoutBridge<I, N>
where
    I: IdGeneratorPort + Send + Sync + 'static,
    N: NotifierPort + Send + Sync + 'static,
{
    /// Synchronous producer entry for the inline path. Returns at once
    /// when no lane is opted in or the window is empty, copies the
    /// window once and enqueues it onto the per-URI ordered channel.
    fn dispatch_inline_now(&self, uri: &str, bytes_added: &[u8]) {
        if bytes_added.is_empty() || !self.lanes.has_inline_lanes() {
            return;
        }
        let tx = self.inline_channel_for(uri);
        Self::enqueue_dispatch(&tx, Bytes::copy_from_slice(bytes_added));
    }

    /// Resolve (or lazily create) the ordered channel for `uri`. On a
    /// cold URI a fresh bounded channel is created and its consumer task
    /// spawned; on a warm URI the existing sender is cloned. A closed
    /// sender (the consumer exited before a runtime existed) is replaced
    /// in place, and the map guard drops before the spawn so the new
    /// consumer never waits on the shard.
    fn inline_channel_for(&self, uri: &str) -> mpsc::Sender<Bytes> {
        match self.inline_channels.entry(uri.to_string()) {
            Entry::Occupied(mut occupied) => {
                if !occupied.get().is_closed() {
                    return occupied.get().clone();
                }
                let (tx, rx) = mpsc::channel(INLINE_DISPATCH_CHANNEL_CAP);
                *occupied.get_mut() = tx.clone();
                drop(occupied);
                self.spawn_inline_consumer(uri.to_string(), rx);
                tx
            }
            Entry::Vacant(vacant) => {
                let (tx, rx) = mpsc::channel(INLINE_DISPATCH_CHANNEL_CAP);
                vacant.insert(tx.clone());
                self.spawn_inline_consumer(uri.to_string(), rx);
                tx
            }
        }
    }

    /// Push one byte window onto the ordered channel. `try_send` keeps
    /// the synchronous producer non-blocking; a full channel is
    /// backpressure (bounded memory) — the newest window is dropped and
    /// logged, never silently. A closed channel means the consumer
    /// already reaped a lane-less URI, so the target subscriber is gone
    /// and dropping is correct.
    fn enqueue_dispatch(tx: &mpsc::Sender<Bytes>, window: Bytes) {
        match tx.try_send(window) {
            Err(TrySendError::Full(dropped)) => {
                debug!(
                    "inline backpressure: channel full; dropping newest {len} byte(s) to bound memory",
                    len = dropped.len(),
                );
            }
            Ok(()) | Err(TrySendError::Closed(_)) => {}
        }
    }

    /// Spawn the long-lived per-URI consumer. Captures only `Arc` clones
    /// so the task stays `'static` without borrowing the bridge. A call
    /// outside a runtime leaves the receiver dropped, which closes the
    /// channel; the next dispatch replaces it.
    fn spawn_inline_consumer(&self, uri: String, rx: mpsc::Receiver<Bytes>) {
        let Ok(handle) = Handle::try_current() else {
            return;
        };
        let notifier = Arc::clone(&self.notifier);
        let lanes = Arc::clone(&self.lanes);
        let channels = Arc::clone(&self.inline_channels);
        let inline_max_bytes = self.inline_max_bytes;
        let coalesce_ms = self.coalesce_ms;
        handle.spawn(async move {
            Self::run_inline_consumer(
                &notifier,
                &lanes,
                &channels,
                uri,
                rx,
                inline_max_bytes,
                coalesce_ms,
            )
            .await;
        });
    }

    /// Drop every byte already queued on `receiver` without awaiting.
    fn drain_pending(receiver: &mut mpsc::Receiver<Bytes>) {
        while receiver.try_recv().is_ok() {}
    }

    /// Drain the per-URI channel FIFO, coalescing windows before ship.
    ///
    /// One flush accumulates every window that is immediately available,
    /// waits out the coalescing period when one is configured and the
    /// accumulated window is still under the per-notification cap, and
    /// then ships the whole window through [`Self::flush_pending`]. The
    /// pending buffer is bounded at four times the per-notification cap
    /// (never below 128 KiB).
    ///
    /// Teardown: `recv()` returns `None` once every sender is dropped;
    /// additionally, after [`INLINE_CONSUMER_IDLE_CHECK`] of idle the
    /// consumer reaps itself iff the URI has no live lanes. The
    /// `remove_if` predicate runs under the channels-shard write lock, so
    /// a concurrent producer's `inline_channel_for` is serialized against
    /// the removal: a URI with a live lane is never torn down under a
    /// racing producer.
    async fn run_inline_consumer(
        notifier: &Arc<N>,
        lanes: &Arc<SubscriberLaneAdapter<I>>,
        channels: &Arc<InlineChannels>,
        uri: String,
        mut rx: mpsc::Receiver<Bytes>,
        inline_max_bytes: usize,
        coalesce_ms: u64,
    ) {
        // `0` means "no split", not "one byte": keep the default cap as
        // the coalescing threshold so the window still accumulates.
        let flush_at = match inline_max_bytes {
            0 => DEFAULT_INLINE_MAX_BYTES,
            cap => cap,
        };
        let max_pending = 4 * inline_max_bytes.max(32 * 1024);
        loop {
            let first = match timeout(INLINE_CONSUMER_IDLE_CHECK, rx.recv()).await {
                Ok(Some(window)) => window,
                Ok(None) => break,
                Err(_elapsed)
                    if channels
                        .remove_if(&uri, |_, _| lanes.lanes_for_uri(&uri).is_empty())
                        .is_some() =>
                {
                    // The URI had no lanes; drop any last-moment
                    // enqueue for safety, then exit.
                    Self::drain_pending(&mut rx);
                    break;
                }
                Err(_elapsed) => continue,
            };
            let pending =
                Self::accumulate(&mut rx, first, flush_at, max_pending, coalesce_ms).await;
            Self::flush_pending(notifier, lanes, &uri, &pending, inline_max_bytes).await;
        }
    }

    /// Grow one flush window from `first`.
    ///
    /// With coalescing on, the window also takes every chunk already
    /// queued up to the per-notification cap and then waits out the
    /// coalescing period to top up to the pending bound. With the knob
    /// at `0` the window is exactly one producer write, so each write
    /// ships on its own.
    async fn accumulate(
        rx: &mut mpsc::Receiver<Bytes>,
        first: Bytes,
        flush_at: usize,
        max_pending: usize,
        coalesce_ms: u64,
    ) -> Vec<u8> {
        let mut pending = Vec::from(first.as_ref());
        if coalesce_ms == 0 {
            return pending;
        }
        while pending.len() < flush_at {
            let Ok(window) = rx.try_recv() else {
                break;
            };
            pending.extend_from_slice(&window);
        }
        if pending.len() < flush_at {
            sleep(Duration::from_millis(coalesce_ms)).await;
            while pending.len() < max_pending {
                let Ok(window) = rx.try_recv() else {
                    break;
                };
                pending.extend_from_slice(&window);
            }
        }
        pending
    }

    /// Compose and ship one coalesced window to every eligible lane.
    ///
    /// `seq` and `cursor_after` are minted here, so fragments of one
    /// window stay contiguous and gap-free. A paused lane still composes
    /// (the cursor and seq keep advancing) but ships nothing; a lane
    /// without a peer or without the opt-in is skipped.
    async fn flush_pending(
        notifier: &Arc<N>,
        lanes: &Arc<SubscriberLaneAdapter<I>>,
        uri: &str,
        pending: &[u8],
        inline_max_bytes: usize,
    ) {
        if pending.is_empty() {
            return;
        }
        for lane in lanes.lanes_for_uri(uri) {
            if !lane.inline_push.load(Ordering::Acquire) {
                continue;
            }
            let Some(peer) = lane.peer().map(Arc::clone) else {
                continue;
            };
            let fragments = Self::compose_inline_payload(&lane, uri, pending, inline_max_bytes);
            if lane.paused.load(Ordering::Acquire) || fragments.is_empty() {
                continue;
            }
            Self::ship_inline_fragments(notifier, &lane, peer, fragments).await;
        }
    }
}

/// Whether a resource URI carries UTF-8 text. ADR 0012 phase 4 limits
/// inline push to `shell://`, `command://`, and `serial://` URIs; the
/// binary schemes skip the UTF-8 back-walk so the splitter falls back
/// to the raw byte boundary.
fn is_text_uri(uri: &str) -> bool {
    uri.starts_with("shell://") || uri.starts_with("command://") || uri.starts_with("serial://")
}

impl<I, N> LaneNotifierBridge for LaneFanoutBridge<I, N>
where
    I: IdGeneratorPort + Send + Sync + 'static,
    N: NotifierPort + Send + Sync + 'static,
{
    fn notify_lanes<'a>(
        &'a self,
        uri: &'a str,
        bytes_added: usize,
    ) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        // ADR 0012 phase 9 -- the legacy broadcast pipeline now uses
        // this method only for the legacy `resources/updated`
        // delivery on the debouncer cadence. Producers that have the
        // real byte tail in scope drive the inline branch via
        // [`Self::notify_inline_bytes`] (trait method
        // `notify_lanes_inline`) synchronously, BEFORE the byte
        // counter feeds the debouncer. The legacy tick therefore never
        // composes an inline payload and never duplicates an inline
        // push; `bytes_added` still reaches `record_notify` so the
        // lane `bytes_sent` counter tracks the delivered window.
        Box::pin(async move { self.notify_legacy_window(uri, bytes_added).await })
    }

    fn notify_lanes_inline(&self, uri: &str, bytes_added: &[u8]) {
        self.dispatch_inline_now(uri, bytes_added);
    }

    fn notify_lane<'a>(
        &'a self,
        sub_id: &'a SubId,
    ) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            let Some(lane) = self.lanes.lane_by_id(sub_id) else {
                return;
            };
            let Some(peer) = lane.peer().map(Arc::clone) else {
                return;
            };
            self.ship_legacy_notify(&lane, peer, &lane.uri, 0).await;
        })
    }

    fn close_lanes<'a>(&'a self, uri: &'a str) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            // Snapshot first: `close_lane` mutates `by_uri`/`lanes`, so the
            // iteration must not hold a shard guard (it does not; the
            // snapshot copies `Arc`s).
            let lanes = self.lanes.lanes_for_uri(uri);
            for lane in lanes {
                let _ = self.lanes.close_lane(&lane.sub_id).await;
            }
        })
    }

    fn gc_closed_lanes(&self) -> Vec<String> {
        let mut uris: Vec<String> = Vec::new();
        for summary in self.lanes.list_subs() {
            let Some(lane) = self.lanes.lane_by_id(&summary.sub_id) else {
                continue;
            };
            let Some(peer) = lane.peer() else {
                continue;
            };
            if !peer.is_closed() {
                continue;
            }
            if !uris.iter().any(|uri| uri == &lane.uri) {
                uris.push(lane.uri.clone());
            }
            // Synchronous close: the close sink then drops the lane's
            // cursors and releases the debouncer only when no live
            // consumer remains, so a live peer on the same URI keeps its
            // lane. No runtime is needed.
            let _ = self.lanes.close_lane_sync(&lane.sub_id);
        }
        uris
    }

    fn remove_inline_channel(&self, uri: &str) {
        self.inline_channels.remove(uri);
    }

    fn has_inline_lanes(&self) -> bool {
        self.lanes.has_inline_lanes()
    }
}

/// Install the lane lifetime link: the presence query and the close hook.
///
/// Both handles are weak, so the link forms no cycle; `on_close` lets the
/// caller compose the mux unregister around it. Home is this module because it
/// already holds the lane adapter and is installed into the registry, so no
/// lower layer imports `crate::composition` for it.
pub fn install_lane_lifetime<N>(
    registry: &Arc<MemoryRegistry<N>>,
    adapter: &Arc<SubscriberLaneAdapter<UuidIds>>,
    on_close: impl Fn(&SubId) + Send + Sync + 'static,
) where
    N: NotifierPort + Send + Sync + 'static,
{
    let weak_lanes = Arc::downgrade(adapter);
    registry.install_lane_presence(Arc::new(move |uri: &str| {
        weak_lanes
            .upgrade()
            .is_some_and(|lanes| !lanes.lanes_for_uri(uri).is_empty())
    }));
    let weak_registry = Arc::downgrade(registry);
    adapter.install_close_sink(Box::new(
        move |sub_id, uri, peer_id, peer_has_other_lane| {
            on_close(sub_id);
            if let Some(registry) = weak_registry.upgrade() {
                registry.on_lane_closed(sub_id, uri, peer_id, peer_has_other_lane);
            }
        },
    ));
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "tests use unwrap/expect for brevity per AGENTS.md test policy"
)]
mod tests {
    use super::{DEFAULT_INLINE_MAX_BYTES, LaneFanoutBridge};
    use crate::adapters::id_generator::uuid::UuidIds;
    use crate::adapters::subscription::lane_bridge::mpsc;
    use crate::adapters::subscription::subscriber_lane::LaneState;
    use crate::adapters::subscription::subscriber_lane::SubscriberLaneAdapter;
    use crate::domain::error::DomainError;
    use crate::domain::filter_rule::FilterRule;
    use crate::domain::inline_payload::InlinePayload;
    use crate::domain::lag_policy::LagPolicy;
    use crate::domain::peer_id::PeerId;
    use crate::domain::subscription::SubId;
    use crate::domain::subscription_lifetime::SubscriptionLifetime;
    use crate::ports::lane_admin::LaneAdmin;
    use crate::ports::lane_policy::LanePolicy;
    use crate::ports::local_subscriber_lane_async::SubscriberLaneAsync;
    use crate::ports::notifier::LaneNotifierBridge;
    use crate::ports::notifier::NotifierPort;
    use crate::ports::notifier::PeerHandle;
    use crate::ports::resource_kind::ResourceKind;
    use crate::ports::subscriber_lane::SubscriberLanePort;
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;
    use tokio::time::sleep;

    #[derive(Debug, Default)]
    struct RecordingNotifier {
        resource_events: Mutex<Vec<(PeerId, String)>>,
        inline_events: Mutex<Vec<(PeerId, InlinePayload)>>,
    }

    impl NotifierPort for RecordingNotifier {
        async fn notify_resource_updated(
            &self,
            peer: Arc<dyn PeerHandle>,
            uri: &str,
        ) -> Result<(), DomainError> {
            self.resource_events
                .lock()
                .unwrap()
                .push((peer.id(), uri.to_string()));
            Ok(())
        }

        async fn notify_ssh_output(
            &self,
            peer: Arc<dyn PeerHandle>,
            payload: InlinePayload,
        ) -> Result<(), DomainError> {
            self.inline_events
                .lock()
                .unwrap()
                .push((peer.id(), payload));
            Ok(())
        }
    }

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
    }

    impl PeerHandle for StubPeer {
        fn id(&self) -> PeerId {
            self.id.clone()
        }

        fn is_closed(&self) -> bool {
            self.closed.load(Ordering::Relaxed)
        }
    }

    fn ids() -> Arc<UuidIds> {
        Arc::new(UuidIds)
    }

    fn adapter() -> Arc<SubscriberLaneAdapter<UuidIds>> {
        SubscriberLaneAdapter::new(ids(), 16, 8, 64)
    }

    fn policy(peer: Arc<dyn PeerHandle>) -> LanePolicy {
        LanePolicy {
            lag_policy: LagPolicy::Snapshot,
            lifetime: SubscriptionLifetime::Manual,
            filter: FilterRule::None,
            buffer_size: 4,
            peer: Some(peer),
        }
    }

    async fn open_lane(
        a: &SubscriberLaneAdapter<UuidIds>,
        peer: Arc<dyn PeerHandle>,
        uri: &str,
    ) -> Arc<LaneState> {
        let sid = a
            .open_lane(
                uri.to_string(),
                ResourceKind::Shell,
                "test".to_string(),
                policy(peer),
            )
            .await
            .unwrap();
        a.lanes_for_uri(uri)
            .into_iter()
            .find(|l| l.sub_id == sid)
            .expect("lane present after open")
    }

    /// Bridge that ships one notification per producer write.
    fn bridge(
        a: Arc<SubscriberLaneAdapter<UuidIds>>,
        n: Arc<RecordingNotifier>,
        inline_max: usize,
    ) -> Arc<LaneFanoutBridge<UuidIds, RecordingNotifier>> {
        LaneFanoutBridge::with_inline_limits(a, n, inline_max, 0)
    }

    /// Bridge with an explicit coalescing window.
    fn coalescing_bridge(
        a: Arc<SubscriberLaneAdapter<UuidIds>>,
        n: Arc<RecordingNotifier>,
        inline_max: usize,
        coalesce_ms: u64,
    ) -> Arc<LaneFanoutBridge<UuidIds, RecordingNotifier>> {
        LaneFanoutBridge::with_inline_limits(a, n, inline_max, coalesce_ms)
    }

    /// Wait until at least `wanted` inline events landed, then return them.
    async fn wait_inline_events(
        n: &RecordingNotifier,
        wanted: usize,
    ) -> Vec<(PeerId, InlinePayload)> {
        for _ in 0..400 {
            let seen = n.inline_events.lock().unwrap().len();
            if seen >= wanted {
                break;
            }
            sleep(Duration::from_millis(5)).await;
        }
        n.inline_events.lock().unwrap().clone()
    }

    async fn resume_lane(
        a: &SubscriberLaneAdapter<UuidIds>,
        b: &LaneFanoutBridge<UuidIds, RecordingNotifier>,
        sub_id: &SubId,
    ) -> Result<bool, DomainError> {
        let was_paused = a.resume_lane(sub_id).await?;
        if was_paused {
            b.notify_lane(sub_id).await;
        }
        Ok(was_paused)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn compose_returns_none_when_inline_push_off() {
        let a = adapter();
        let lane = open_lane(&a, StubPeer::new("p1"), "shell://x/output").await;
        let out = LaneFanoutBridge::<UuidIds, RecordingNotifier>::compose_inline_payload(
            &lane,
            "shell://x/output",
            &[1, 2, 3],
            DEFAULT_INLINE_MAX_BYTES,
        );
        assert!(
            out.is_empty(),
            "expected no fragments when inline_push is off"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn compose_returns_payload_when_inline_push_on() {
        let a = adapter();
        let lane = open_lane(&a, StubPeer::new("p1"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);
        let fragments = LaneFanoutBridge::<UuidIds, RecordingNotifier>::compose_inline_payload(
            &lane,
            "shell://x/output",
            b"hello",
            DEFAULT_INLINE_MAX_BYTES,
        );
        assert_eq!(fragments.len(), 1);
        let payload = &fragments[0];
        assert_eq!(payload.bytes, b"hello".to_vec());
        assert_eq!(payload.uri, "shell://x/output");
        assert_eq!(payload.seq, 0);
        assert_eq!(payload.cursor_after, 5);
        assert!(!payload.truncated);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn seq_monotonic_per_lane() {
        let a = adapter();
        let lane = open_lane(&a, StubPeer::new("p1"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);
        let p0 = LaneFanoutBridge::<UuidIds, RecordingNotifier>::compose_inline_payload(
            &lane,
            "shell://x/output",
            b"a",
            DEFAULT_INLINE_MAX_BYTES,
        );
        let p1 = LaneFanoutBridge::<UuidIds, RecordingNotifier>::compose_inline_payload(
            &lane,
            "shell://x/output",
            b"b",
            DEFAULT_INLINE_MAX_BYTES,
        );
        let p2 = LaneFanoutBridge::<UuidIds, RecordingNotifier>::compose_inline_payload(
            &lane,
            "shell://x/output",
            b"c",
            DEFAULT_INLINE_MAX_BYTES,
        );
        assert_eq!(p0[0].seq, 0);
        assert_eq!(p1[0].seq, 1);
        assert_eq!(p2[0].seq, 2);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn cursor_monotonic_per_lane() {
        let a = adapter();
        let lane = open_lane(&a, StubPeer::new("p1"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);
        let p0 = LaneFanoutBridge::<UuidIds, RecordingNotifier>::compose_inline_payload(
            &lane,
            "shell://x/output",
            &vec![0_u8; 10],
            DEFAULT_INLINE_MAX_BYTES,
        );
        let p1 = LaneFanoutBridge::<UuidIds, RecordingNotifier>::compose_inline_payload(
            &lane,
            "shell://x/output",
            &vec![0_u8; 20],
            DEFAULT_INLINE_MAX_BYTES,
        );
        let p2 = LaneFanoutBridge::<UuidIds, RecordingNotifier>::compose_inline_payload(
            &lane,
            "shell://x/output",
            &vec![0_u8; 5],
            DEFAULT_INLINE_MAX_BYTES,
        );
        assert_eq!(p0[0].cursor_after, 10);
        assert_eq!(p1[0].cursor_after, 30);
        assert_eq!(p2[0].cursor_after, 35);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn multi_fragment_write_reserves_contiguous_non_overlapping_seq() {
        // BUG #4 regression: a write that splits into N fragments must
        // reserve N seq slots, so the NEXT write starts at base + N and
        // never reuses a seq already assigned to a trailing fragment.
        let a = adapter();
        let lane = open_lane(&a, StubPeer::new("peer-bug4"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);
        // 64 KiB at a 32 KiB cap -> 2 fragments, seq 0 and 1.
        let first = LaneFanoutBridge::<UuidIds, RecordingNotifier>::compose_inline_payload(
            &lane,
            "shell://x/output",
            &vec![b'a'; 64 * 1024],
            32 * 1024,
        );
        // The very next write must start at seq 2, not reuse seq 1.
        let second = LaneFanoutBridge::<UuidIds, RecordingNotifier>::compose_inline_payload(
            &lane,
            "shell://x/output",
            b"tail",
            32 * 1024,
        );
        assert_eq!(first.len(), 2);
        assert_eq!(first[0].seq, 0);
        assert_eq!(first[1].seq, 1);
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].seq, 2, "next write must not reuse seq 1");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn inline_writes_are_minted_in_producer_order() {
        // Two back-to-back producer writes to the SAME uri must have
        // their seq/cursor minted in call order. The per-URI FIFO
        // consumer is the only minter, so receive order pins the
        // assignment order on every runtime.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = bridge(Arc::clone(&a), Arc::clone(&n), DEFAULT_INLINE_MAX_BYTES);
        let lane = open_lane(&a, StubPeer::new("peer-order"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);

        b.notify_lanes_inline("shell://x/output", b"AAAA");
        b.notify_lanes_inline("shell://x/output", b"BBBBBB");

        let events = wait_inline_events(&n, 2).await;
        assert_eq!(events.len(), 2, "one notification per write");
        // seq is producer-ordered: first write gets 0, second gets 1.
        assert_eq!(events[0].1.seq, 0);
        assert_eq!(events[1].1.seq, 1);
        // cursor accumulates in producer order: 4 then 4 + 6 = 10.
        assert_eq!(events[0].1.cursor_after, 4);
        assert_eq!(events[1].1.cursor_after, 10);
        // Payload bytes are preserved verbatim on each write.
        assert_eq!(events[0].1.bytes, b"AAAA".to_vec());
        assert_eq!(events[1].1.bytes, b"BBBBBB".to_vec());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn back_to_back_inline_writes_delivered_in_seq_order() {
        // BUG #6 fix -- two back-to-back synchronous producer writes to
        // the SAME uri must be DELIVERED (not just minted) in seq order.
        // The old code spawned one detached send task per write, whose
        // notifier awaits raced on the multi-thread runtime and could put
        // seq=1 on the wire before seq=0. The single per-URI FIFO consumer
        // guarantees receive order == producer order == send order.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = bridge(Arc::clone(&a), Arc::clone(&n), DEFAULT_INLINE_MAX_BYTES);
        let lane = open_lane(&a, StubPeer::new("peer-fifo"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);

        // Drive the synchronous producer hook twice in a row on this
        // thread (mirrors one resource reader task's sequential writes).
        b.notify_lanes_inline("shell://x/output", b"AAAA");
        b.notify_lanes_inline("shell://x/output", b"BBBBBB");

        // Delivery is via the spawned consumer; wait for both to land.
        let mut delivered = 0;
        for _ in 0..400 {
            delivered = n.inline_events.lock().unwrap().len();
            if delivered >= 2 {
                break;
            }
            sleep(Duration::from_millis(5)).await;
        }
        assert!(
            delivered >= 2,
            "consumer did not deliver both inline events (got {delivered})"
        );

        let events = n.inline_events.lock().unwrap().clone();
        assert_eq!(events.len(), 2, "exactly two inline events delivered");
        // Delivered in seq order, not just minted in seq order.
        assert_eq!(events[0].1.seq, 0, "first delivery must be seq 0");
        assert_eq!(events[0].1.bytes, b"AAAA".to_vec());
        assert_eq!(events[0].1.cursor_after, 4);
        assert_eq!(events[1].1.seq, 1, "second delivery must be seq 1");
        assert_eq!(events[1].1.bytes, b"BBBBBB".to_vec());
        assert_eq!(events[1].1.cursor_after, 10);
    }

    #[test]
    fn inline_burst_is_coalesced_sync() {
        inline_burst_is_coalesced();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn inline_burst_is_coalesced() {
        // A burst inside one coalescing window must ship as a handful of
        // notifications, not one per write, and lose no byte.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = coalescing_bridge(Arc::clone(&a), Arc::clone(&n), DEFAULT_INLINE_MAX_BYTES, 50);
        let lane = open_lane(&a, StubPeer::new("peer-burst"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);

        let mut produced = Vec::new();
        for i in 0_u16..1_000 {
            let chunk = i.to_be_bytes();
            produced.extend_from_slice(&chunk);
            b.notify_lanes_inline("shell://x/output", &chunk);
        }

        let first = wait_inline_events(&n, 1).await;
        assert!(!first.is_empty(), "the consumer shipped nothing");
        // Let the window elapse and the flush finish.
        sleep(Duration::from_millis(120)).await;
        let events = n.inline_events.lock().unwrap().clone();
        assert!(
            events.len() < 1_000,
            "the burst was not coalesced: {} notifications",
            events.len()
        );
        let delivered: Vec<u8> = events.iter().flat_map(|e| e.1.bytes.clone()).collect();
        assert_eq!(delivered, produced, "coalescing lost or reordered bytes");
    }

    #[test]
    fn coalesced_fragments_keep_seq_and_cursor_monotonic_sync() {
        coalesced_fragments_keep_seq_and_cursor_monotonic();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn coalesced_fragments_keep_seq_and_cursor_monotonic() {
        // A flush larger than the per-notification cap splits at flush
        // time; seq and cursor_after must stay strictly increasing and
        // gap-free, with the last cursor equal to the produced total.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = coalescing_bridge(Arc::clone(&a), Arc::clone(&n), 1_024, 50);
        let lane = open_lane(&a, StubPeer::new("peer-coalesce"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);

        for _ in 0..3 {
            b.notify_lanes_inline("shell://x/output", &[b'z'; 1_024]);
        }
        let events = wait_inline_events(&n, 3).await;
        assert_eq!(events.len(), 3, "three full fragments expected");
        for window in events.windows(2) {
            assert!(
                window[0].1.seq < window[1].1.seq,
                "seq must strictly increase"
            );
            assert!(
                window[0].1.cursor_after < window[1].1.cursor_after,
                "cursor_after must strictly increase"
            );
        }
        assert_eq!(events[0].1.seq, 0);
        assert_eq!(events[2].1.seq, 2);
        assert_eq!(events[2].1.cursor_after, 3 * 1_024);
    }

    #[test]
    fn inline_coalesce_zero_ships_per_write_sync() {
        inline_coalesce_zero_ships_per_write();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn inline_coalesce_zero_ships_per_write() {
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = coalescing_bridge(Arc::clone(&a), Arc::clone(&n), DEFAULT_INLINE_MAX_BYTES, 0);
        let lane = open_lane(&a, StubPeer::new("peer-nocoalesce"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);

        b.notify_lanes_inline("shell://x/output", b"first");
        b.notify_lanes_inline("shell://x/output", b"second");

        let events = wait_inline_events(&n, 2).await;
        assert_eq!(events.len(), 2, "the knob at 0 ships one per write");
        assert_eq!(events[0].1.bytes, b"first".to_vec());
        assert_eq!(events[1].1.bytes, b"second".to_vec());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn closed_inline_channel_is_replaced_on_next_dispatch() {
        // A closed sender left in the map (its consumer exited) must be
        // replaced, not returned, or delivery would stay dead.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = bridge(Arc::clone(&a), Arc::clone(&n), DEFAULT_INLINE_MAX_BYTES);
        let lane = open_lane(&a, StubPeer::new("peer-replace"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);
        let (dead_tx, dead_rx) = mpsc::channel(4);
        drop(dead_rx);
        b.inline_channels
            .insert("shell://x/output".to_string(), dead_tx);

        b.notify_lanes_inline("shell://x/output", b"recovered");

        let events = wait_inline_events(&n, 1).await;
        assert_eq!(events.len(), 1, "the replacement consumer did not run");
        assert_eq!(events[0].1.bytes, b"recovered".to_vec());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn inline_max_zero_still_coalesces() {
        // `0` means "no split"; it must not collapse the coalescing
        // threshold to one byte.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = coalescing_bridge(Arc::clone(&a), Arc::clone(&n), 0, 50);
        let lane = open_lane(&a, StubPeer::new("peer-zero-cap"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);

        let mut produced = Vec::new();
        for i in 0_u16..100 {
            let chunk = i.to_be_bytes();
            produced.extend_from_slice(&chunk);
            b.notify_lanes_inline("shell://x/output", &chunk);
        }
        let first = wait_inline_events(&n, 1).await;
        assert!(!first.is_empty(), "the consumer shipped nothing");
        sleep(Duration::from_millis(120)).await;
        let events = n.inline_events.lock().unwrap().clone();
        assert!(
            events.len() < 100,
            "the zero cap disabled coalescing: {} notifications",
            events.len()
        );
        let delivered: Vec<u8> = events.iter().flat_map(|e| e.1.bytes.clone()).collect();
        assert_eq!(delivered, produced);
    }

    #[test]
    fn legacy_notify_records_the_delivered_byte_count_sync() {
        legacy_notify_records_the_delivered_byte_count();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn legacy_notify_records_the_delivered_byte_count() {
        // The legacy tick carries the window length it was woken by, so
        // the lane `bytes_sent` counter moves for a delivered window,
        // while no inline payload is composed a second time.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = bridge(Arc::clone(&a), Arc::clone(&n), DEFAULT_INLINE_MAX_BYTES);
        let lane = open_lane(&a, StubPeer::new("peer-legacy-bytes"), "shell://x/output").await;

        b.notify_lanes("shell://x/output", 7).await;

        let stats = a.stats_snapshot(&lane.sub_id).expect("lane present");
        assert_eq!(stats.events_sent, 1);
        assert_eq!(stats.bytes_sent, 7, "the delivered window is recorded");
        assert!(
            n.inline_events.lock().unwrap().is_empty(),
            "the legacy tick must not duplicate the inline push"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn notify_lanes_inline_path_calls_notify_ssh_output_alongside_legacy() {
        // ADR 0012 phase 5 D3 fix -- legacy notify_resource_updated
        // continues to fire on the debouncer cadence; inline payloads
        // ship IN ADDITION to the legacy event for opted-in lanes.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = bridge(Arc::clone(&a), Arc::clone(&n), DEFAULT_INLINE_MAX_BYTES);
        let lane = open_lane(&a, StubPeer::new("peer-inline"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);
        let bytes: Vec<u8> = (0_u8..10).collect();
        b.notify_all_bytes("shell://x/output", &bytes).await;
        let inline = n.inline_events.lock().unwrap().clone();
        let legacy = n.resource_events.lock().unwrap().clone();
        assert_eq!(inline.len(), 1, "exactly one inline notify");
        assert_eq!(inline[0].0.as_str(), "peer-inline");
        assert_eq!(inline[0].1.bytes, bytes);
        assert_eq!(inline[0].1.seq, 0);
        assert_eq!(inline[0].1.cursor_after, 10);
        assert_eq!(
            legacy.len(),
            1,
            "legacy notify_resource_updated must still fire alongside inline"
        );
        assert_eq!(legacy[0].1, "shell://x/output");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn notify_lanes_legacy_path_unchanged_when_inline_off() {
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = bridge(Arc::clone(&a), Arc::clone(&n), DEFAULT_INLINE_MAX_BYTES);
        let _lane = open_lane(&a, StubPeer::new("peer-legacy"), "shell://x/output").await;
        b.notify_all_bytes("shell://x/output", b"abc").await;
        let inline = n.inline_events.lock().unwrap().clone();
        let legacy = n.resource_events.lock().unwrap().clone();
        assert!(
            inline.is_empty(),
            "inline notifications must not fire on opt-out lanes"
        );
        assert_eq!(legacy.len(), 1, "legacy notify fires exactly once");
        assert_eq!(legacy[0].1, "shell://x/output");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn notify_lanes_inline_split_fragments() {
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = bridge(Arc::clone(&a), Arc::clone(&n), 32 * 1024);
        let lane = open_lane(&a, StubPeer::new("peer-split"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);
        let bytes = vec![b'a'; 64 * 1024];
        b.notify_all_bytes("shell://x/output", &bytes).await;
        let inline = n.inline_events.lock().unwrap().clone();
        assert_eq!(inline.len(), 2, "expected 2 fragments for 64 KiB / 32 KiB");
        assert_eq!(inline[0].1.seq, 0);
        assert_eq!(inline[1].1.seq, 1);
        assert_eq!(inline[0].1.bytes.len(), 32 * 1024);
        assert_eq!(inline[1].1.bytes.len(), 32 * 1024);
        let total_len: usize = inline.iter().map(|e| e.1.bytes.len()).sum();
        assert_eq!(total_len, 64 * 1024);
        assert_eq!(inline[1].1.cursor_after, 64 * 1024);
        assert!(inline[0].1.truncated, "first fragment must be truncated");
        assert!(
            !inline[1].1.truncated,
            "final fragment must not be truncated"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn notify_lanes_text_uri_utf8_safe_split() {
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = bridge(Arc::clone(&a), Arc::clone(&n), 32 * 1024);
        let lane = open_lane(&a, StubPeer::new("peer-utf8"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);
        let mut bytes = vec![b'a'; (32 * 1024) - 1];
        bytes.extend_from_slice(&[0xC3, 0xA9]);
        bytes.extend_from_slice(b"trailing");
        let total = bytes.len();
        b.notify_all_bytes("shell://x/output", &bytes).await;
        let inline = n.inline_events.lock().unwrap().clone();
        assert_eq!(inline.len(), 2);
        assert_eq!(inline[0].1.bytes.len(), (32 * 1024) - 1);
        assert_eq!(*inline[0].1.bytes.last().unwrap(), b'a');
        let second = &inline[1].1.bytes;
        assert_eq!(second[0], 0xC3);
        assert_eq!(second[1], 0xA9);
        assert_eq!(&second[2..], b"trailing");
        assert_eq!(inline[1].1.cursor_after, total as u64);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn inline_events_and_bytes_counters_increment() {
        // ADR 0012 phase 5 D2 fix -- per-lane inline observability
        // counters must climb monotonically per fragment shipped.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = bridge(Arc::clone(&a), Arc::clone(&n), 32 * 1024);
        let lane = open_lane(&a, StubPeer::new("peer-counter"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);
        let total = 96_usize * 1024;
        let bytes = vec![b'a'; total];
        b.notify_all_bytes("shell://x/output", &bytes).await;
        let inline_events = lane.inline_events_sent.load(Ordering::Relaxed);
        let inline_bytes = lane.inline_bytes_sent.load(Ordering::Relaxed);
        let recorded = n.inline_events.lock().unwrap().len();
        // 96 KiB at 32 KiB cap = 3 fragments.
        assert_eq!(recorded, 3, "expected 3 fragments at 32 KiB cap");
        assert_eq!(inline_events, 3, "events counter must climb per fragment");
        assert_eq!(
            inline_bytes,
            u64::try_from(total).unwrap_or(u64::MAX),
            "bytes counter must equal total bytes shipped"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn notify_lanes_fires_both_legacy_and_inline_on_opt_in() {
        // ADR 0012 phase 5 D3 fix -- BOTH notify_resource_updated
        // and notify_ssh_output fire when the lane has opted in and
        // bytes are non-empty.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = bridge(Arc::clone(&a), Arc::clone(&n), 32 * 1024);
        let lane = open_lane(&a, StubPeer::new("peer-both"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);
        b.notify_all_bytes("shell://x/output", b"hello").await;
        let inline = n.inline_events.lock().unwrap().clone();
        let legacy = n.resource_events.lock().unwrap().clone();
        assert_eq!(inline.len(), 1, "exactly one inline event for hello");
        assert_eq!(
            legacy.len(),
            1,
            "exactly one legacy notify_resource_updated event"
        );
        assert_eq!(legacy[0].1, "shell://x/output");
        assert_eq!(inline[0].1.uri, "shell://x/output");
    }

    #[test]
    fn paused_lane_receives_no_delivery_until_resume_sync() {
        paused_lane_receives_no_delivery_until_resume();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn paused_lane_receives_no_delivery_until_resume() {
        // `sub_pause` promises that subsequent events stop reaching the
        // consumer until `sub_resume`. The delivery path must consult
        // the pause flag.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = bridge(Arc::clone(&a), Arc::clone(&n), DEFAULT_INLINE_MAX_BYTES);
        let lane = open_lane(&a, StubPeer::new("peer-pause"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);
        a.pause(&lane.sub_id).await.unwrap();
        b.notify_all_bytes("shell://x/output", b"while-paused")
            .await;
        assert!(
            n.resource_events.lock().unwrap().is_empty(),
            "legacy notify must not reach a paused lane"
        );
        assert!(
            n.inline_events.lock().unwrap().is_empty(),
            "inline push must not reach a paused lane"
        );
        resume_lane(&a, &b, &lane.sub_id).await.unwrap();
        b.notify_all_bytes("shell://x/output", b"after-resume")
            .await;
        // The resume itself sends one catch-up notification; the write
        // after it sends one more.
        assert_eq!(n.resource_events.lock().unwrap().len(), 2);
        assert_eq!(n.inline_events.lock().unwrap().len(), 1);
    }

    #[test]
    fn pause_does_not_gate_another_lane_on_the_same_uri_sync() {
        pause_does_not_gate_another_lane_on_the_same_uri();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn pause_does_not_gate_another_lane_on_the_same_uri() {
        // Pause is per lane. A second lane bound to the same URI must keep
        // receiving on the same fan-out tick.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = bridge(Arc::clone(&a), Arc::clone(&n), DEFAULT_INLINE_MAX_BYTES);
        let paused = open_lane(&a, StubPeer::new("peer-a"), "shell://x/output").await;
        let _running = open_lane(&a, StubPeer::new("peer-b"), "shell://x/output").await;
        a.pause(&paused.sub_id).await.unwrap();
        b.notify_all_bytes("shell://x/output", b"burst").await;
        let events = n.resource_events.lock().unwrap().clone();
        assert_eq!(events.len(), 1, "only the running lane delivers");
        assert_eq!(events[0].0.as_str(), "peer-b");
    }

    #[test]
    fn resume_of_a_running_lane_sends_no_extra_notification_sync() {
        resume_of_a_running_lane_sends_no_extra_notification();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn resume_of_a_running_lane_sends_no_extra_notification() {
        // A resume of a lane that is not paused is a no-op: no catch-up
        // notification may be emitted.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let _b = bridge(Arc::clone(&a), Arc::clone(&n), DEFAULT_INLINE_MAX_BYTES);
        let lane = open_lane(&a, StubPeer::new("peer-run"), "shell://x/output").await;
        resume_lane(&a, &_b, &lane.sub_id).await.unwrap();
        assert!(
            n.resource_events.lock().unwrap().is_empty(),
            "resuming a running lane must not notify"
        );
    }

    #[test]
    fn resume_after_a_quiet_pause_sends_exactly_one_notification_sync() {
        resume_after_a_quiet_pause_sends_exactly_one_notification();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn resume_after_a_quiet_pause_sends_exactly_one_notification() {
        // The catch-up signal is what tells a paused consumer to read.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let _b = bridge(Arc::clone(&a), Arc::clone(&n), DEFAULT_INLINE_MAX_BYTES);
        let lane = open_lane(&a, StubPeer::new("peer-quiet"), "shell://x/output").await;
        a.pause(&lane.sub_id).await.unwrap();
        resume_lane(&a, &_b, &lane.sub_id).await.unwrap();
        assert_eq!(n.resource_events.lock().unwrap().len(), 1);
    }

    #[test]
    fn paused_inline_lane_keeps_cursor_and_seq_monotonic_across_the_gap_sync() {
        paused_inline_lane_keeps_cursor_and_seq_monotonic_across_the_gap();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn paused_inline_lane_keeps_cursor_and_seq_monotonic_across_the_gap() {
        // While paused the fragment is composed (seq/cursor advance) but
        // not shipped. The next shipped fragment must carry the absolute
        // cursor and a seq that jumped by the paused fragment count.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = bridge(Arc::clone(&a), Arc::clone(&n), DEFAULT_INLINE_MAX_BYTES);
        let lane = open_lane(&a, StubPeer::new("peer-gap"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);
        b.notify_all_bytes("shell://x/output", b"aaaaa").await;
        a.pause(&lane.sub_id).await.unwrap();
        b.notify_all_bytes("shell://x/output", b"bbbbb").await;
        resume_lane(&a, &b, &lane.sub_id).await.unwrap();
        b.notify_all_bytes("shell://x/output", b"cccc").await;
        let events = n.inline_events.lock().unwrap().clone();
        assert_eq!(events.len(), 2, "the paused fragment is not shipped");
        assert_eq!(events[0].1.seq, 0);
        assert_eq!(events[0].1.cursor_after, 5);
        assert_eq!(events[1].1.seq, 2, "seq jumped over the paused fragment");
        assert_eq!(
            events[1].1.cursor_after, 14,
            "cursor_after is the absolute produced offset"
        );
        assert_eq!(events[1].1.bytes, b"cccc".to_vec());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn paused_lane_counters_do_not_advance() {
        // Delivery counters count what reached the peer. A paused write
        // must leave them untouched; the write after resume advances them.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = bridge(Arc::clone(&a), Arc::clone(&n), DEFAULT_INLINE_MAX_BYTES);
        let lane = open_lane(&a, StubPeer::new("peer-counters"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);
        a.pause(&lane.sub_id).await.unwrap();
        b.notify_all_bytes("shell://x/output", b"while-paused")
            .await;
        let stats = a.stats_snapshot(&lane.sub_id).expect("lane present");
        assert_eq!(stats.events_sent, 0);
        assert_eq!(stats.bytes_sent, 0);
        assert_eq!(lane.inline_events_sent.load(Ordering::Relaxed), 0);
        assert_eq!(lane.inline_bytes_sent.load(Ordering::Relaxed), 0);
        resume_lane(&a, &b, &lane.sub_id).await.unwrap();
        b.notify_all_bytes("shell://x/output", b"ok").await;
        let stats = a.stats_snapshot(&lane.sub_id).expect("lane present");
        assert_eq!(stats.events_sent, 2, "the catch-up and the write");
        assert_eq!(stats.bytes_sent, 2);
        assert_eq!(lane.inline_events_sent.load(Ordering::Relaxed), 1);
        assert_eq!(lane.inline_bytes_sent.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn paused_lane_inline_only_path_is_gated_sync() {
        paused_lane_inline_only_path_is_gated();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn paused_lane_inline_only_path_is_gated() {
        // `notify_inline_bytes` is the producer entry; the gate sits
        // before its send.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = bridge(Arc::clone(&a), Arc::clone(&n), DEFAULT_INLINE_MAX_BYTES);
        let lane = open_lane(&a, StubPeer::new("peer-inline-only"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);
        a.pause(&lane.sub_id).await.unwrap();
        b.notify_inline_bytes("shell://x/output", b"paused").await;
        assert!(n.inline_events.lock().unwrap().is_empty());
        resume_lane(&a, &b, &lane.sub_id).await.unwrap();
        b.notify_inline_bytes("shell://x/output", b"running").await;
        assert_eq!(n.inline_events.lock().unwrap().len(), 1);
    }

    #[test]
    fn paused_lane_enqueues_no_inline_dispatch_sync() {
        paused_lane_enqueues_no_inline_dispatch();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn paused_lane_enqueues_no_inline_dispatch() {
        // A window flushed while the lane is paused still composes (seq
        // and cursor advance) but ships nothing, so the write after the
        // resume jumps the sequence.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = coalescing_bridge(
            Arc::clone(&a),
            Arc::clone(&n),
            DEFAULT_INLINE_MAX_BYTES,
            100,
        );
        let lane = open_lane(&a, StubPeer::new("peer-prepare"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);

        b.notify_lanes_inline("shell://x/output", b"aa");
        let delivered = wait_inline_events(&n, 1).await;
        assert_eq!(delivered.len(), 1);
        assert_eq!(delivered[0].1.seq, 0);

        a.pause(&lane.sub_id).await.unwrap();
        b.notify_lanes_inline("shell://x/output", b"bb");
        // Let the window elapse so the flush runs while paused.
        sleep(Duration::from_millis(250)).await;
        assert_eq!(
            n.inline_events.lock().unwrap().len(),
            1,
            "the paused write must not ship"
        );

        resume_lane(&a, &b, &lane.sub_id).await.unwrap();
        b.notify_lanes_inline("shell://x/output", b"cc");
        let delivered = wait_inline_events(&n, 2).await;
        assert_eq!(delivered.len(), 2);
        assert_eq!(delivered[1].1.seq, 2, "seq jumped over the paused window");
        assert_eq!(delivered[1].1.cursor_after, 6);
    }

    #[test]
    fn queued_inline_bytes_are_dropped_when_the_lane_is_paused_sync() {
        queued_inline_bytes_are_dropped_when_the_lane_is_paused();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn queued_inline_bytes_are_dropped_when_the_lane_is_paused() {
        // The pause lands after the enqueue but before the flush; the
        // ship-time pause check still wins.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = coalescing_bridge(
            Arc::clone(&a),
            Arc::clone(&n),
            DEFAULT_INLINE_MAX_BYTES,
            100,
        );
        let lane = open_lane(&a, StubPeer::new("peer-ship"), "shell://x/output").await;
        a.inline_push(&lane.sub_id, true);

        b.notify_lanes_inline("shell://x/output", b"queued");
        a.pause(&lane.sub_id).await.unwrap();
        sleep(Duration::from_millis(250)).await;
        assert!(n.inline_events.lock().unwrap().is_empty());

        resume_lane(&a, &b, &lane.sub_id).await.unwrap();
        b.notify_lanes_inline("shell://x/output", b"after");
        let delivered = wait_inline_events(&n, 1).await;
        assert_eq!(delivered.len(), 1);
        assert_eq!(delivered[0].1.bytes, b"after".to_vec());
        assert_eq!(delivered[0].1.seq, 1, "the queued window kept its slot");
    }

    #[test]
    fn pause_unknown_lane_returns_sub_not_found_sync() {
        pause_unknown_lane_returns_sub_not_found();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn pause_unknown_lane_returns_sub_not_found() {
        let a = adapter();
        let err = a
            .pause_lane(&SubId::new("ghost".to_string()))
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::SubNotFound(_)));
    }

    #[test]
    fn resume_of_a_lane_closed_while_paused_returns_sub_not_found_sync() {
        resume_of_a_lane_closed_while_paused_returns_sub_not_found();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn resume_of_a_lane_closed_while_paused_returns_sub_not_found() {
        let a = adapter();
        let lane = open_lane(&a, StubPeer::new("peer-closed"), "shell://x/output").await;
        let b = bridge(
            Arc::clone(&a),
            Arc::new(RecordingNotifier::default()),
            DEFAULT_INLINE_MAX_BYTES,
        );
        a.pause(&lane.sub_id).await.unwrap();
        a.close(&lane.sub_id).await.unwrap();
        let err = resume_lane(&a, &b, &lane.sub_id).await.unwrap_err();
        assert!(matches!(err, DomainError::SubNotFound(_)));
    }

    #[test]
    fn adapter_and_bridge_are_released_after_drop_sync() {
        adapter_and_bridge_are_released_after_drop();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn adapter_and_bridge_are_released_after_drop() {
        // The adapter and the bridge must not keep each other alive: the
        // HTTP transport builds one composition per session, so a cycle
        // would retain every closed session's lanes.
        let a = adapter();
        let n = Arc::new(RecordingNotifier::default());
        let b = bridge(Arc::clone(&a), Arc::clone(&n), DEFAULT_INLINE_MAX_BYTES);
        let weak_a = Arc::downgrade(&a);
        let weak_b = Arc::downgrade(&b);
        drop(a);
        drop(b);
        drop(n);
        assert!(weak_a.upgrade().is_none(), "adapter retained");
        assert!(weak_b.upgrade().is_none(), "bridge retained");
    }
}
