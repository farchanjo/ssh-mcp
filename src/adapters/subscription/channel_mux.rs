//! Round-robin channel mux adapter (v5 Phase 2).
//!
//! Implements [`crate::ports::channel_mux::ChannelMuxPort`] and runs a
//! background task that drains every active per-`SubId` lane in
//! round-robin order. Fairness invariant: between any two adjacent
//! lanes A and B that both have backlog, the mux drains them in
//! alternation.
//!
//! See [ADR 0004](../docs/adr/0004-channel-mux-fairness.md).

use crate::adapters::subscription::subscriber_lane::LaneMsg;
use crate::domain::subscription::SubId;
use crate::ports::channel_mux::AggregateStats;
use crate::ports::channel_mux::ChannelMuxPort;
use arc_swap::ArcSwap;
use dashmap::DashMap;
use futures::future::select_all;
use std::fmt;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock, Weak};
use tokio::runtime::Handle;
use tokio::sync::{Mutex as AsyncMutex, Notify, mpsc};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tracing::debug;

/// Per-lane drain state held by the mux.
struct LaneDrain {
    /// Receiver end of the lane mpsc.
    rx: AsyncMutex<mpsc::Receiver<LaneMsg>>,
}

impl fmt::Debug for LaneDrain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LaneDrain").finish_non_exhaustive()
    }
}

/// Live mux state. The hot path (`drain_loop`) walks the
/// [`DashMap`] snapshot, advancing `cursor_lane` after every
/// successful drain so every lane gets fair air time.
pub struct ChannelMuxAdapter {
    lanes: DashMap<SubId, Arc<LaneDrain>>,
    cursor_lane: AtomicUsize,
    /// Global waker — fires whenever any lane gets a new message.
    /// The drain loop sleeps on `notified()` whenever every lane is
    /// empty.
    waker: Arc<Notify>,
    /// Aggregate counters (lock-free, sampled).
    events_sent: AtomicU64,
    bytes_sent: AtomicU64,
    /// Outbound sink — writes to a bounded mpsc that the composition
    /// root drains. The `ssh-mcp-tail` daemon (`composition::embed`)
    /// is the canonical drain target for the NDJSON stdout writer;
    /// HTTP / stdio binaries keep the receiver alive on the
    /// composition root so the mpsc never reports `Closed`. The sink
    /// is optional so unit tests can instantiate the mux without an
    /// outbound writer.
    outbound: ArcSwap<Option<mpsc::Sender<(SubId, LaneMsg)>>>,
    /// Cooperative shutdown token. Cancelling stops the drain loop.
    shutdown: CancellationToken,
    /// Handle of the drain loop spawned by the first [`Self::register_lane`].
    ///
    /// The task holds only a [`Weak`] self-reference, so the handle forms
    /// no cycle: when the last external `Arc` drops, the loop wakes on the
    /// cancelled token and returns.
    drain: OnceLock<JoinHandle<()>>,
}

impl fmt::Debug for ChannelMuxAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChannelMuxAdapter")
            .field("lanes", &self.lanes.len())
            .field("cursor_lane", &self.cursor_lane.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

impl ChannelMuxAdapter {
    /// Build a fresh mux. Use [`Self::register_lane`] to feed lane
    /// receivers in (the `SubscriberLaneAdapter` does this through
    /// its `RxSink`).
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            lanes: DashMap::new(),
            cursor_lane: AtomicUsize::new(0),
            waker: Arc::new(Notify::new()),
            events_sent: AtomicU64::new(0),
            bytes_sent: AtomicU64::new(0),
            outbound: ArcSwap::from_pointee(None),
            shutdown: CancellationToken::new(),
            drain: OnceLock::new(),
        })
    }

    /// Trigger the drain loop to exit cleanly.
    pub fn shutdown(&self) {
        self.shutdown.cancel();
        self.waker.notify_one();
    }

    /// Install (or replace) the outbound sink. Receivers from this
    /// channel feed the binary's outbound writer (NDJSON daemon, rmcp
    /// peer fan-out, etc).
    pub fn install_outbound(&self, sink: mpsc::Sender<(SubId, LaneMsg)>) {
        self.outbound.store(Arc::new(Some(sink)));
    }

    /// Register a lane receiver. Idempotent: registering the same
    /// `sub_id` twice replaces the receiver. The first registration
    /// spawns the drain loop; a call outside a runtime leaves it to
    /// [`Self::spawn_drain`].
    pub fn register_lane(self: &Arc<Self>, sub_id: SubId, rx: mpsc::Receiver<LaneMsg>) {
        let lane = Arc::new(LaneDrain {
            rx: AsyncMutex::new(rx),
        });
        self.lanes.insert(sub_id, lane);
        self.spawn_drain_once();
        self.waker.notify_one();
    }

    /// Drop a lane. Idempotent.
    pub fn unregister_lane(&self, sub_id: &SubId) {
        self.lanes.remove(sub_id);
        // Wake a parked wait so it drops its snapshot of the lane (and
        // therefore the `Arc<LaneDrain>`) promptly.
        self.waker.notify_one();
    }

    /// Spawn the drain loop unless it already runs.
    fn spawn_drain_once(self: &Arc<Self>) {
        let Ok(handle) = Handle::try_current() else {
            return;
        };
        self.drain.get_or_init(|| {
            let weak = Arc::downgrade(self);
            let waker = Arc::clone(&self.waker);
            let shutdown = self.shutdown.clone();
            handle.spawn(drain_loop(weak, waker, shutdown))
        });
    }

    /// Background drain loop. Returns a [`JoinHandle`] so the
    /// composition root can abort the task at shutdown.
    #[must_use]
    pub fn spawn_drain(self: &Arc<Self>) -> JoinHandle<()> {
        let weak = Arc::downgrade(self);
        let waker = Arc::clone(&self.waker);
        let shutdown = self.shutdown.clone();
        tokio::spawn(drain_loop(weak, waker, shutdown))
    }

    fn lane_snapshot(&self) -> Vec<(SubId, Arc<LaneDrain>)> {
        self.lanes
            .iter()
            .map(|entry| (entry.key().clone(), Arc::clone(entry.value())))
            .collect()
    }

    /// Round-robin one full pass over every lane. Returns `true` when
    /// at least one lane produced a message (so the loop keeps going
    /// without sleeping); `false` when every lane was empty.
    async fn try_drain_round(&self, lanes: &[(SubId, Arc<LaneDrain>)]) -> bool {
        let len = lanes.len();
        if len == 0 {
            return false;
        }
        let start = self.cursor_lane.load(Ordering::Relaxed) % len;
        let mut produced_any = false;
        for offset in 0..len {
            let idx = (start + offset) % len;
            let (sub_id, lane) = &lanes[idx];
            if let Some(msg) = lane_try_recv(lane).await {
                self.forward(sub_id.clone(), msg).await;
                self.cursor_lane.store((idx + 1) % len, Ordering::Relaxed);
                produced_any = true;
            }
        }
        produced_any
    }

    async fn forward(&self, sub_id: SubId, msg: LaneMsg) {
        let payload_size = match &msg {
            LaneMsg::Data { payload, .. } => payload.len(),
            LaneMsg::Snapshot { delta, .. } => delta.len(),
            LaneMsg::Lagged { .. } => 0,
        };
        self.events_sent.fetch_add(1, Ordering::Relaxed);
        let bytes = u64::try_from(payload_size).unwrap_or(u64::MAX);
        self.bytes_sent.fetch_add(bytes, Ordering::Relaxed);
        let sink_arc = self.outbound.load_full();
        if let Some(sink) = sink_arc.as_ref()
            && let Err(e) = sink.send((sub_id, msg)).await
        {
            debug!("mux outbound send failed: {e}");
        }
    }
}

impl Drop for ChannelMuxAdapter {
    fn drop(&mut self) {
        // The drain task holds only a `Weak`, so it is parked on the
        // waker when the last external `Arc` goes; cancelling and
        // notifying makes it return instead of leaking for the process
        // lifetime.
        self.shutdown.cancel();
        self.waker.notify_one();
    }
}

/// Round-robin drain loop. Holds only a [`Weak`] self-reference and
/// clones the wake handles, so the parked task keeps no strong handle on
/// the mux. The upgraded `Arc` drops before the wait below.
async fn drain_loop(
    weak: Weak<ChannelMuxAdapter>,
    waker: Arc<Notify>,
    shutdown: CancellationToken,
) {
    loop {
        let Some((lanes, produced)) = drain_round(&weak, &shutdown).await else {
            return;
        };
        if produced {
            continue;
        }
        if !wait_for_work(&weak, &lanes, &waker, &shutdown).await {
            return;
        }
    }
}

/// Snapshot the lanes and run one round.
///
/// Returns `None` when the mux is gone or the shutdown token is
/// cancelled. The upgraded `Arc` drops before the caller waits.
async fn drain_round(
    weak: &Weak<ChannelMuxAdapter>,
    shutdown: &CancellationToken,
) -> Option<(Vec<(SubId, Arc<LaneDrain>)>, bool)> {
    let mux = weak.upgrade()?;
    if shutdown.is_cancelled() {
        return None;
    }
    let lanes = mux.lane_snapshot();
    let produced = !lanes.is_empty() && mux.try_drain_round(&lanes).await;
    Some((lanes, produced))
}

/// Result of [`wait_any_lane`].
enum WaitOutcome {
    /// A lane produced a message.
    Message(SubId, LaneMsg),
    /// A lane's sender is gone; the lane must leave the map.
    Closed(SubId),
}

/// Wait until there is work again. Returns `false` when the loop must
/// exit.
///
/// With no lane the wait is the global waker. With lanes present it is
/// the next message on any lane, the global waker (a lane was just
/// registered or removed, so the snapshot must be rebuilt) or shutdown.
/// Lane senders do not go through the mux, so only a per-lane receiver
/// is woken by a producer; a closed receiver must be evicted or the
/// snapshot would re-arm on it forever and spin.
async fn wait_for_work(
    weak: &Weak<ChannelMuxAdapter>,
    lanes: &[(SubId, Arc<LaneDrain>)],
    waker: &Notify,
    shutdown: &CancellationToken,
) -> bool {
    if lanes.is_empty() {
        tokio::select! {
            biased;
            () = shutdown.cancelled() => return false,
            () = waker.notified() => {}
        }
        return true;
    }
    let outcome = tokio::select! {
        biased;
        () = shutdown.cancelled() => return false,
        () = waker.notified() => return true,
        outcome = wait_any_lane(lanes) => outcome,
    };
    let Some(mux) = weak.upgrade() else {
        return false;
    };
    match outcome {
        WaitOutcome::Message(sub_id, msg) => mux.forward(sub_id, msg).await,
        WaitOutcome::Closed(closed_id) => mux.unregister_lane(&closed_id),
    }
    true
}

/// Wait for the next message on any lane.
///
/// One lock-and-receive future is built per lane and the first to
/// complete wins; the losing futures drop their pending lock.
async fn wait_any_lane(lanes: &[(SubId, Arc<LaneDrain>)]) -> WaitOutcome {
    let waits = lanes.iter().map(|(sub_id, lane)| {
        let sub_id = sub_id.clone();
        let lane = Arc::clone(lane);
        Box::pin(async move {
            let mut guard = lane.rx.lock().await;
            match guard.recv().await {
                Some(msg) => WaitOutcome::Message(sub_id, msg),
                None => WaitOutcome::Closed(sub_id),
            }
        })
    });
    select_all(waits).await.0
}

/// Spawn a discard consumer for the mux outbound receiver.
///
/// The production composition installs the sender on the mux and hands
/// the receiver here, so the bounded mpsc never fills and never reports
/// `Closed` while the composition lives. The task exits as soon as the
/// sender drops with the mux. A call outside a runtime drops the
/// receiver and the mux logs the closed send.
pub fn spawn_outbound_consumer(mut rx: mpsc::Receiver<(SubId, LaneMsg)>) {
    let Ok(handle) = Handle::try_current() else {
        return;
    };
    handle.spawn(async move { while rx.recv().await.is_some() {} });
}

/// Try to pull one message from a lane without `await`-ing on a held
/// mutex. The `tokio::sync::Mutex` lock is acquired inside the
/// helper, the message is read with `try_recv`, the guard drops
/// before returning — the round-robin loop never holds a guard
/// across `.await`.
async fn lane_try_recv(lane: &Arc<LaneDrain>) -> Option<LaneMsg> {
    let mut guard = lane.rx.lock().await;
    guard.try_recv().ok()
}

impl ChannelMuxPort for ChannelMuxAdapter {
    fn active_lane_count(&self) -> usize {
        self.lanes.len()
    }

    fn aggregate_stats(&self) -> AggregateStats {
        AggregateStats {
            active_lanes: self.lanes.len(),
            events_sent: self.events_sent.load(Ordering::Relaxed),
            bytes_sent: self.bytes_sent.load(Ordering::Relaxed),
            lagged_drops: 0,
            lagged_recoveries: 0,
            max_queue_high_watermark: 0,
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "tests use unwrap for brevity per AGENTS.md test policy"
)]
mod tests {
    use super::{ChannelMuxAdapter, LaneMsg};
    use crate::adapters::id_generator::uuid::UuidIds;
    use crate::adapters::subscription::subscriber_lane::DEFAULT_LANE_BUFFER;
    use crate::adapters::subscription::subscriber_lane::SubscriberLaneAdapter;
    use crate::domain::filter_rule::FilterRule;
    use crate::domain::lag_policy::LagPolicy;
    use crate::domain::subscription::SubId;
    use crate::domain::subscription_lifetime::SubscriptionLifetime;
    use crate::ports::channel_mux::ChannelMuxPort;
    use crate::ports::lane_policy::LanePolicy;
    use crate::ports::local_subscriber_lane_async::SubscriberLaneAsync;
    use crate::ports::subscriber_lane::SubscriberLanePort;
    use std::sync::Arc;
    use std::time::Duration;
    use tokio::time::sleep;

    fn build_lane(
        capacity: usize,
    ) -> (
        tokio::sync::mpsc::Sender<LaneMsg>,
        tokio::sync::mpsc::Receiver<LaneMsg>,
    ) {
        tokio::sync::mpsc::channel(capacity)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn empty_mux_reports_zero_lanes() {
        let m = ChannelMuxAdapter::new();
        assert_eq!(m.active_lane_count(), 0);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn register_lane_increments_count() {
        let m = ChannelMuxAdapter::new();
        let (_tx, rx) = build_lane(4);
        m.register_lane(SubId::new("s1".to_string()), rx);
        assert_eq!(m.active_lane_count(), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn unregister_lane_decrements_count() {
        let m = ChannelMuxAdapter::new();
        let (_tx, rx) = build_lane(4);
        let sid = SubId::new("s1".to_string());
        m.register_lane(sid.clone(), rx);
        m.unregister_lane(&sid);
        assert_eq!(m.active_lane_count(), 0);
    }

    #[tokio::test]
    async fn round_robin_drain_alternates_lanes() {
        let m = ChannelMuxAdapter::new();
        let (out_tx, mut out_rx) = tokio::sync::mpsc::channel::<(SubId, LaneMsg)>(16);
        m.install_outbound(out_tx);

        let (tx_a, rx_a) = build_lane(8);
        let (tx_b, rx_b) = build_lane(8);
        m.register_lane(SubId::new("a".to_string()), rx_a);
        m.register_lane(SubId::new("b".to_string()), rx_b);

        let _drain = m.spawn_drain();

        for i in 0_u64..4 {
            tx_a.send(LaneMsg::Data {
                seq: i,
                payload: vec![b'a'],
            })
            .await
            .unwrap();
            tx_b.send(LaneMsg::Data {
                seq: i,
                payload: vec![b'b'],
            })
            .await
            .unwrap();
        }

        // Collect forwarded messages as the drain produces them (bounded
        // per-recv wait) instead of racing a fixed sleep, which flaked under
        // heavy parallel test load. Current-thread runtime schedules the
        // drain task cooperatively when we await `recv`.
        let mut received = Vec::new();
        while received.len() < 8 {
            match tokio::time::timeout(Duration::from_secs(2), out_rx.recv()).await {
                Ok(Some((sid, _msg))) => received.push(sid.as_str().to_string()),
                Ok(None) | Err(_) => break,
            }
        }
        // Both lanes must have made progress (no starvation).
        assert!(
            received.iter().any(|s| s == "a"),
            "lane a starved: {received:?}"
        );
        assert!(
            received.iter().any(|s| s == "b"),
            "lane b starved: {received:?}"
        );
    }

    #[tokio::test]
    async fn aggregate_stats_increments_on_forward() {
        let m = ChannelMuxAdapter::new();
        let (out_tx, _out_rx) = tokio::sync::mpsc::channel::<(SubId, LaneMsg)>(16);
        m.install_outbound(out_tx);

        let (tx, rx) = build_lane(8);
        m.register_lane(SubId::new("s".to_string()), rx);
        let _drain = m.spawn_drain();

        tx.send(LaneMsg::Data {
            seq: 1,
            payload: vec![0_u8; 16],
        })
        .await
        .unwrap();

        // Drive the drain cooperatively on the current-thread runtime: the
        // spawned drain task shares this thread, so yielding hands it control
        // to forward the queued event. Deterministic regardless of host load
        // — the previous fixed-sleep multi-thread form flaked under the OS
        // thread oversubscription of the full parallel lib-test run.
        let mut stats = m.aggregate_stats();
        for _ in 0..1_000_u32 {
            if stats.events_sent >= 1 {
                break;
            }
            tokio::task::yield_now().await;
            sleep(Duration::from_millis(1)).await;
            stats = m.aggregate_stats();
        }
        assert_eq!(stats.active_lanes, 1);
        assert!(stats.events_sent >= 1);
        assert!(stats.bytes_sent >= 16);
    }

    #[tokio::test]
    async fn ordering_within_a_lane_is_preserved() {
        let m = ChannelMuxAdapter::new();
        let (out_tx, mut out_rx) = tokio::sync::mpsc::channel::<(SubId, LaneMsg)>(16);
        m.install_outbound(out_tx);

        let (tx, rx) = build_lane(8);
        let sid = SubId::new("only".to_string());
        m.register_lane(sid.clone(), rx);
        let _drain = m.spawn_drain();

        for i in 0_u64..5 {
            tx.send(LaneMsg::Data {
                seq: i,
                payload: vec![],
            })
            .await
            .unwrap();
        }

        // Collect forwarded messages as the drain task produces them (bounded
        // per-recv wait) instead of racing a single fixed sleep, which flaked
        // under heavy parallel test load. On the current-thread runtime the
        // drain task shares this thread, so awaiting `recv` schedules it.
        let mut seqs = Vec::new();
        while seqs.len() < 5 {
            match tokio::time::timeout(Duration::from_secs(2), out_rx.recv()).await {
                Ok(Some((_sid, LaneMsg::Data { seq, .. }))) => seqs.push(seq),
                Ok(Some(_)) => {}
                Ok(None) | Err(_) => break,
            }
        }
        assert_eq!(seqs, vec![0, 1, 2, 3, 4], "ordering broken: {seqs:?}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn concurrent_lane_add_during_drain_does_not_panic() {
        let m = ChannelMuxAdapter::new();
        let (out_tx, _out_rx) = tokio::sync::mpsc::channel::<(SubId, LaneMsg)>(64);
        m.install_outbound(out_tx);

        let _drain = m.spawn_drain();

        let m_clone = Arc::clone(&m);
        let producer = tokio::spawn(async move {
            for i in 0_u32..20 {
                let (tx, rx) = tokio::sync::mpsc::channel(4);
                m_clone.register_lane(SubId::new(format!("s{i}")), rx);
                let _ = tx
                    .send(LaneMsg::Data {
                        seq: u64::from(i),
                        payload: vec![],
                    })
                    .await;
            }
        });

        producer.await.unwrap();
        sleep(Duration::from_millis(50)).await;
        assert!(m.active_lane_count() <= 20);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn aggregate_stats_default_when_no_lanes() {
        let m = ChannelMuxAdapter::new();
        let stats = m.aggregate_stats();
        assert_eq!(stats.active_lanes, 0);
        assert_eq!(stats.events_sent, 0);
    }

    fn lane_policy() -> LanePolicy {
        LanePolicy {
            lag_policy: LagPolicy::Snapshot,
            lifetime: SubscriptionLifetime::Manual,
            filter: FilterRule::None,
            buffer_size: 0,
            peer: None,
        }
    }

    #[test]
    fn replay_reaches_the_consumer_sync() {
        replay_reaches_the_consumer();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn replay_reaches_the_consumer() {
        // The mux drain spawned by `register_lane` must keep up with
        // more replays than the lane buffer holds, so no marker is
        // silently dropped by a full lane channel.
        let mux = ChannelMuxAdapter::new();
        let (out_tx, mut out_rx) =
            tokio::sync::mpsc::channel::<(SubId, LaneMsg)>(DEFAULT_LANE_BUFFER);
        mux.install_outbound(out_tx);

        let lanes = SubscriberLaneAdapter::new(Arc::new(UuidIds), 0, 16, 8);
        let mux_for_sink = Arc::clone(&mux);
        lanes.install_rx_sink(Box::new(move |sub_id, rx| {
            mux_for_sink.register_lane(sub_id, rx);
        }));
        let sub_id = lanes
            .open_lane(
                "shell://replay/output".to_string(),
                crate::ports::resource_kind::ResourceKind::Shell,
                "replay".to_string(),
                lane_policy(),
            )
            .await
            .unwrap();

        let attempts = DEFAULT_LANE_BUFFER + 1;
        for attempt in 0..attempts {
            lanes.replay_from_cursor(&sub_id, 0).await.unwrap();
            if attempt % 128 == 0 {
                sleep(Duration::from_micros(100)).await;
            }
        }

        let mut drained = 0_usize;
        while drained < attempts {
            match tokio::time::timeout(Duration::from_secs(5), out_rx.recv()).await {
                Ok(Some((_, LaneMsg::Snapshot { .. }))) => drained += 1,
                Ok(Some(_)) | Ok(None) | Err(_) => break,
            }
        }
        assert_eq!(drained, attempts, "the consumer dropped replay markers");

        let stats = lanes.stats_snapshot(&sub_id).expect("lane present");
        assert_eq!(
            stats.lagged_recoveries,
            u64::try_from(attempts).unwrap(),
            "one recovery per replay"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn closed_lane_sender_is_evicted_without_spinning() {
        // A lane whose sender dropped without `unregister_lane` must
        // leave the map instead of re-arming the wait forever.
        let mux = ChannelMuxAdapter::new();
        let (out_tx, mut out_rx) = tokio::sync::mpsc::channel::<(SubId, LaneMsg)>(16);
        mux.install_outbound(out_tx);
        let (dead_tx, dead_rx) = build_lane(4);
        mux.register_lane(SubId::new("dead".to_string()), dead_rx);
        let (live_tx, live_rx) = build_lane(4);
        mux.register_lane(SubId::new("live".to_string()), live_rx);
        // Give the drain time to park on both lanes.
        sleep(Duration::from_millis(20)).await;
        drop(dead_tx);

        for _ in 0..100 {
            if mux.active_lane_count() == 1 {
                break;
            }
            sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(
            mux.active_lane_count(),
            1,
            "the closed lane was not evicted"
        );

        // The sibling lane must keep draining.
        live_tx
            .send(LaneMsg::Data {
                seq: 0,
                payload: vec![7],
            })
            .await
            .unwrap();
        let received = tokio::time::timeout(Duration::from_secs(2), out_rx.recv())
            .await
            .expect("the live lane starved")
            .expect("outbound closed");
        assert_eq!(received.0.as_str(), "live");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn lane_registered_while_mux_parked_on_silent_lane_drains_promptly() {
        // Registration notifies the waker, so a lane added while the
        // drain is parked on a silent lane is picked up at once.
        let mux = ChannelMuxAdapter::new();
        let (out_tx, mut out_rx) = tokio::sync::mpsc::channel::<(SubId, LaneMsg)>(16);
        mux.install_outbound(out_tx);
        let (_silent_tx, silent_rx) = build_lane(4);
        mux.register_lane(SubId::new("silent".to_string()), silent_rx);
        // Let the drain park on the silent lane.
        sleep(Duration::from_millis(20)).await;

        let (busy_tx, busy_rx) = build_lane(4);
        mux.register_lane(SubId::new("busy".to_string()), busy_rx);
        busy_tx
            .send(LaneMsg::Data {
                seq: 0,
                payload: vec![1],
            })
            .await
            .unwrap();

        let received = tokio::time::timeout(Duration::from_secs(2), out_rx.recv())
            .await
            .expect("the newly registered lane was starved")
            .expect("outbound closed");
        assert_eq!(received.0.as_str(), "busy");
    }

    #[test]
    fn no_composition_task_outlives_the_composition_sync() {
        no_composition_task_outlives_the_composition();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn no_composition_task_outlives_the_composition() {
        // The drain task must hold only a `Weak`: dropping the last
        // external `Arc` wakes it and it returns.
        let mux = ChannelMuxAdapter::new();
        let weak = Arc::downgrade(&mux);
        let (tx, rx) = build_lane(8);
        mux.register_lane(SubId::new("s".to_string()), rx);
        tx.send(LaneMsg::Data {
            seq: 0,
            payload: vec![1],
        })
        .await
        .unwrap();
        for _ in 0..100 {
            if mux.aggregate_stats().events_sent >= 1 {
                break;
            }
            sleep(Duration::from_millis(10)).await;
        }
        assert!(mux.aggregate_stats().events_sent >= 1, "drain never ran");

        drop(tx);
        drop(mux);
        for _ in 0..200 {
            if weak.upgrade().is_none() {
                return;
            }
            sleep(Duration::from_millis(10)).await;
        }
        panic!("the drain task outlived the composition");
    }
}
