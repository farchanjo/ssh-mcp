# Implementation Plan: Subscription Stability and Producer Buffers

## Overview

Five mechanisms, one patch. A per-resource `FlushState` (`bytes` +
`dirty`) gates the debouncer arms; a terminal-resource operation flushes once,
closes lanes, drops peers, stops the task and removes every per-resource map;
`resources/read` is bounded by one shared UTF-8-safe window helper and
truncation compensation reaches both registries and the serial cursor; the
hot maps become per-kind arrays so a warm producer write allocates nothing and
inline bursts are coalesced by the existing per-URI consumer; the shell,
command and serial histories become chunk lists behind `ArcSwap` so a publish
copies only new bytes.

The work is confined to `src/adapters/subscription/`,
`src/adapters/ssh/`, `src/adapters/sftp/`, `src/adapters/serial/`,
`src/adapters/output_stream/`, `src/application/`, `src/ports/`,
`src/domain/`, `src/infra/mcp/`, `src/composition/`, `tests/` and the corpus.
No wire artifact changes. Three environment variables are added, each with a
`0` escape.

`research.md` holds the line evidence. This plan settles Q-3, Q-8 and Q-9 and
fixes every mechanism.

## Technical Approach

### 1. `FlushState` and the pacing gate (FR-001 to FR-004; D-1)

New private module `src/adapters/subscription/flush_state.rs`, declared in
`src/adapters/subscription/mod.rs`:

```rust
pub(crate) struct FlushState {
    pub(crate) bytes: AtomicUsize,
    pub(crate) dirty: AtomicBool,
}

impl FlushState {
    pub(crate) const fn new() -> Self;
    pub(crate) fn mark_dirty(&self) { self.dirty.store(true, Ordering::Release); }
    pub(crate) fn add(&self, n: usize) -> usize {
        self.mark_dirty();
        self.bytes.fetch_add(n, Ordering::Relaxed)
    }
    pub(crate) fn take(&self) -> (bool, usize) {
        let dirty = self.dirty.swap(false, Ordering::AcqRel);
        let bytes = self.bytes.swap(0, Ordering::Relaxed);
        (dirty, bytes)
    }
}
```

`mark_dirty` uses `Release`; `take` uses `AcqRel` so a reader that observes
the cleared flag also observes the byte value. `Relaxed` on `bytes` is sound:
the flag carries the happens-before, and the window is a coalescing hint. A
concurrent `take` that swaps the flag before `add` stores it either sees
`dirty = true` or sees `bytes > 0`; the lost increment lands in the next
window. The gate is `dirty || bytes > 0`.

`bytes_since_flush` changes from `DashMap<ResourceKey, Arc<AtomicUsize>>` to a
per-kind array of `DashMap<String, Arc<FlushState>>` (D-4). The field name is
kept so 008's `reg.bytes_since_flush.len()` compiles unchanged.

`poke` and `record_bytes` in both `MemoryRegistry` and `SubscriptionRegistry`:

```rust
fn poke(&self, kind: ResourceKind, resource_id: &str) {
    let state = self.flush_state(kind, resource_id); // get or insert
    state.mark_dirty();
    if let Some(waker) = self.wakers[kind.index()].get(resource_id) {
        waker.notify_one();
    }
}

fn record_bytes(&self, kind: ResourceKind, resource_id: &str, bytes_added: usize) {
    if bytes_added == 0 {
        return;
    }
    let state = self.flush_state(kind, resource_id);
    let prev = state.add(bytes_added);
    if self.flush_bytes_threshold == 0 {
        return;
    }
    let new = prev.saturating_add(bytes_added);
    if prev < self.flush_bytes_threshold
        && new >= self.flush_bytes_threshold
    {
        if let Some(notify) = self.flush_now[kind.index()].get(resource_id) {
            notify.notify_one();
        }
    }
}
```

`add` returns the previous value so the threshold branch keeps the current
first-crosser rule without a second load. `flush_now` is notified only on a
crossing; with threshold `0` the `waker` or force-flush arm delivers.

`broadcast_and_reset` takes the state, broadcasts when pending, and records
`last_broadcast = Instant::now()`:

```rust
async fn broadcast_and_reset(reg, uri, state) -> bool {
    let (dirty, bytes) = state.take();
    if !dirty && bytes == 0 { return false; }
    broadcast(reg, uri, bytes).await;
    true
}
```

The task loop keeps the biased order but changes three arms. The cooldown
clock is `Option<Instant>`; `pace` never subtracts past the epoch:

```rust
async fn pace(last: &mut Option<Instant>, cooldown: Duration) {
    if let Some(prev) = *last {
        let elapsed = prev.elapsed();
        if elapsed < cooldown {
            time::sleep(cooldown - elapsed).await;
        }
    }
    *last = Some(Instant::now());
}

let mut last_broadcast: Option<Instant> = None;

biased;
() = flush_now.notified() => {
    let (dirty, bytes) = state.take();
    if !dirty && bytes == 0 { continue; }
    pace(&mut last_broadcast, cooldown).await;
    let (d2, b2) = state.take();
    registry.byte_triggered_flushes.fetch_add(1, Ordering::Relaxed);
    broadcast(&registry, &uri, bytes.saturating_add(b2)).await;
}
() = waker.notified() => {
    let sleep = time::sleep(debounce);
    tokio::pin!(sleep);
    let via_flush = tokio::select! {
        biased;
        () = flush_now.notified() => true,
        () = sleep => false,
    };
    let (dirty, bytes) = state.take();
    if !dirty && bytes == 0 { continue; }
    pace(&mut last_broadcast, cooldown).await;
    let (d2, b2) = state.take();
    if via_flush {
        registry.byte_triggered_flushes.fetch_add(1, Ordering::Relaxed);
    }
    broadcast(&registry, &uri, bytes.saturating_add(b2)).await;
}
_ = force_flush_tick.tick() => {
    let (dirty, bytes) = state.take();
    if !dirty && bytes == 0 { continue; }
    broadcast(&registry, &uri, bytes).await;
    last_broadcast = Some(Instant::now());
}
_ = keepalive_tick.tick() => {
    let (_, bytes) = state.take();
    broadcast(&registry, &uri, bytes).await;
    last_broadcast = Some(Instant::now());
}
```

`flush_now` is the first branch of the nested `select!` with `biased;`, so a
crossing wins over the sleep; when it does, the arm increments
`byte_triggered_flushes` even though the outer `flush_now` arm did not run.
`Option<Instant>` removes the `Instant::now() - cooldown` underflow panic.
`bytes.saturating_add(b2)` removes the overflow panic. Abort cancels a
cooldown sleep. The cooldown is `resolve_notify_flush_now_min_ms()` (new
resolver, default 10, clamp `[0, 1_000]`); `0` skips the sleep. A clean
`waker` wake still `continue`s before `pace`.

`legacy.rs` mirrors the struct, the gate and both arms with the same ordering
and the same resolver. Its `byte_triggered_flushes` counter keeps its name.

### 2. Resource end and the port extensions (FR-005 to FR-009, FR-013, FR-019; D-2)

`ProducerForwarder` (`src/ports/notifier.rs:100-127`) gains three defaulted
methods so every existing fake compiles:

```rust
fn forward_compensate_truncation(&self, uri: &str, bytes_dropped: u64);
fn forward_resource_end(&self, kind: ResourceKind, id: &str);
fn forward_gc_closed_lanes(&self) -> usize;
```

`LaneNotifierBridge` (`:139-182`) gains two methods:

```rust
fn close_lanes<'a>(&'a self, uri: &'a str)
    -> Pin<Box<dyn Future<Output = ()> + Send + 'a>>;
fn gc_closed_lanes(&self) -> Vec<String> { Vec::new() }
fn remove_inline_channel(&self, uri: &str) {}
```

`LaneFanoutBridge` implements `close_lanes` by collecting
`lanes_for_uri_public(uri)` and awaiting `SubscriberLaneAsync::close_lane` for
each id; errors are swallowed. `gc_closed_lanes` scans `lanes.list()`, spawns
one close task for every lane whose `LaneState.peer()` is `Some(peer)` and
`peer.is_closed()`, and returns the distinct URIs. `remove_inline_channel`
removes the `inline_channels` entry so the map cannot outlive the resource.
The bridge already holds the adapter (`lane_bridge.rs:99`); no new handle is
created, and the adapter close sink holds `Weak<MemoryRegistry>`
(`lane_bridge.rs:552-572`), so no cycle forms.

Application modules must not name `crate::adapters::subscription::legacy`
(D-03/P-01), so the terminal call crosses a port. New file
`src/ports/resource_end.rs`, declared in `src/ports/mod.rs`:

```rust
pub trait ResourceEndSink: fmt::Debug + Send + Sync + 'static {
    fn end(&self, kind: ResourceKind, id: &str);
    fn terminal(&self, kind: ResourceKind, id: &str) {
        self.end(kind, id);
    }
}
```

The composition root owns `struct SubscriptionEndSink;` in new
`src/composition/resource_end.rs`; `terminal` calls
`SUBSCRIPTION_REGISTRY.next_seq`, `poke` and `end_resource`, and `end` calls
`end_resource`. `RsyncSyncDeps`, `DisconnectSessionUseCase` and
`DisconnectAgentUseCase` gain `resource_end: Option<Arc<dyn ResourceEndSink>>`
with a `with_resource_end` builder; the existing constructors set `None`, so
hand-built tests keep compiling and simply skip the terminal call. Adapter
callers (command, shell, transfer, serial, forward) keep calling the legacy
singleton directly because they already live in `adapters`.

`MemoryRegistry` gains:

```rust
pub fn end_resource(&self, kind: ResourceKind, id: &str) {
    let Ok(handle) = tokio::runtime::Handle::try_current() else { return };
    let Some(registry) = self.self_ref.upgrade() else { return };
    handle.spawn(async move { registry.finish_resource(kind, id).await; });
}

pub async fn finish_resource(&self, kind: ResourceKind, id: &str) {
    let uri = format_uri(kind, id);
    let (dirty, bytes) = self.flush_state(kind, id).take();
    if dirty || bytes > 0 {
        broadcast(self, &uri, bytes).await;
    }
    if let Some(bridge) = self.lane_bridge.load_full().as_ref() {
        bridge.close_lanes(&uri).await;
        bridge.remove_inline_channel(&uri);
    }
    let peers: Vec<PeerId> = self.peers_for_uri(&uri);
    for peer in peers {
        self.unsubscribe_sync(&peer, &uri);
    }
    self.force_stop_uri(&uri);
    self.remove_resource_state(kind, id, &uri);
}
```

`peers_for_uri` collects `subscribers[uri]` peer ids under one read guard and
drops it before the loop.

`force_stop_uri` is `release_if_idle_uri` without the consumer check: it takes
the `debounce_tasks` entry and removes the task and the wakeup maps. The
`unsubscribe_sync` calls before it already release when the lane list is empty;
the second call is a no-op. `remove_resource_state` removes
`bytes_since_flush[kind][id]`, `sequence_counters[kind][id]`,
`event_tails[kind][id]`, every `peer_progress`/`sub_progress` key whose URI is
`uri`, and `bridge`'s inline channel entry through
`LaneNotifierBridge::remove_inline_channel(uri)`.

The task holds `Arc<MemoryRegistry>` only for its short life; it holds no
guard across `.await`. `Handle::try_current` means a caller outside a runtime
returns without panicking (P-03); the state is then cleaned by the next
consumer or process exit. `finish_resource` is public so a deterministic
caller (and the tests) can await the cleanup instead of spawning.

`SubscriptionRegistry` gains `pub fn end_resource(&self, kind, id)`: forward
through the installed `ProducerForwarder`, collect the URI's peer ids and
`drop_peer` each, stop the task, then remove its own `bytes_since_flush`,
`sequence_counters`, `wakers`, `flush_now`, `debounce_tasks`, and every
`peer_progress` key for the URI. Its local `compensate_truncation` calls
`forward_compensate_truncation` after the local walk.

Terminal callers (all one line, after the existing terminal work):

| Path | File | Insert |
| --- | --- | --- |
| command completed | `src/adapters/ssh/internal/client.rs:757-764` | `SUBSCRIPTION_REGISTRY.end_resource(Command, id)` |
| command failed | `:659-663`, `:720-731`, `:925-931` | same |
| command cancelled | `:781-803` | same |
| command timeout | `:806-817` | same |
| shell close | `src/adapters/ssh/russh_adapter.rs:784-818` | `end_resource(Shell, id)` |
| remote shell EOF | `:1498-1527` | after the tail flush: `shell_status_sink.mark_closed`, `shell_registration_sink.unregister`, `end_resource(Shell, id)`; `ShellReaderHandles` (`:1449-1458`) gains the two sink handles, filled by `bind_shell` (`:1327-1372`) |
| transfer terminal | `src/adapters/sftp/internal/sftp.rs:795-854` | `end_resource(Transfer, id)` in each finalizer |
| serial close | `src/adapters/serial/state.rs:399-406` | `next_seq` + `poke` + `end_resource(Serial, id)` before removal |
| serial reader EOF | `:573-595`, `:625-629` | same before `deregister_reader` |
| rsync terminal | `src/application/rsync_sync.rs:795-813` | `resource_end.as_ref().map(\|s\| s.terminal(Rsync, id))` |
| forward close | `src/adapters/ssh/russh_adapter.rs:890-897` | `end_resource(Forward, id)` |
| session forward teardown | `:437-450` | same per record |
| session disconnect | `src/application/disconnect_session.rs:202-222` | `close_lanes_for_resource(session_id)` and `resource_end.as_ref().map(\|s\| s.end(Session, session_id))` |
| agent disconnect | `src/application/disconnect_agent.rs:200-221` | same |

`ForwardRecord` (`:900-907`) gains `forward_id: Arc<str>`, set from
`route.forward_id` before the task moves it, so both close paths know the id.
`run_peer_gc_tick` (`legacy.rs:663-675`) calls
`forwarder.forward_gc_closed_lanes()`; `MemoryRegistry` implements it as
`gc_closed_peers()` followed by `bridge.gc_closed_lanes()` and one
`end_resource` per returned URI.

### 3. Lifetime reaper (FR-010; D-2)

`LaneState` gains:

```rust
pub opened_at_ms: u64,
pub last_activity_ms: AtomicU64,
```

`build` sets both to `now_ms()`. `record_notify` and `advance_cursor` store
`now_ms()` with `Relaxed`. `SubscriberLaneAdapter` gains
`reaper: OnceLock<JoinHandle<()>>`, `reaper_cancel: CancellationToken` and
`inline_lanes: AtomicUsize`. `Drop` for the adapter calls
`self.reaper_cancel.cancel()`, so the parked task wakes and exits at once.

`open_lane` calls `ensure_reaper()` after a successful insert. The reaper is
spawned once with `tokio::spawn` from the async `open_lane`; it holds
`Weak<SubscriberLaneAdapter<I>>`, and the upgraded `Arc` is dropped before it
parks:

```rust
loop {
    let expired: Vec<SubId> = {
        let Some(adapter) = weak.upgrade() else { return };
        let now = now_ms();
        let expired = adapter.lanes.iter().filter_map(|entry| {
            let lane = entry.value();
            let expired = match lane.lifetime {
                SubscriptionLifetime::Manual => false,
                SubscriptionLifetime::AutoClose { grace_ms } =>
                    now.saturating_sub(lane.last_activity_ms.load(Relaxed))
                        >= u64::from(grace_ms),
                SubscriptionLifetime::Lease { ttl_secs } =>
                    now.saturating_sub(lane.opened_at_ms)
                        >= u64::from(ttl_secs).saturating_mul(1_000),
            };
            expired.then(|| lane.sub_id.clone())
        }).collect();
        expired
    }; // the upgraded Arc is dropped here, before the await below
    for sub_id in expired {
        let Some(adapter) = weak.upgrade() else { return };
        let _ = adapter.close_lane(&sub_id).await;
    } // each upgraded Arc is dropped before the next await
    tokio::select! {
        biased;
        () = cancel.cancelled() => return,
        () = time::sleep(REAPER_TICK) => {}
    }
}
```

The parked `select!` holds no `Arc`, only the cloned `CancellationToken` and a
timer. When the adapter is gone the upgrade fails and the task returns; the
`Drop` cancel makes the return immediate instead of up to 250 ms later. No
task outlives its composition. `grace_ms = 0` and `ttl_secs = 0` expire on
the first tick. A paused lane still expires. Expiry calls the normal
`close_lane`, which fires the close sink and therefore `release_if_idle_uri`.

### 4. Read cap and compensation (FR-014 to FR-016, Q-3; D-3)

Resolver in `src/adapters/config/internal/mod.rs`:
`resolve_resource_read_max_bytes() -> usize`, default
`DEFAULT_RESOURCE_READ_MAX_BYTES = 64 * 1024`, clamp
`[RESOURCE_READ_MAX_BYTES_MIN = 1_024, RESOURCE_READ_MAX_BYTES_MAX = 1_048_576]`,
`0` returns `0` (disabled). `COMMAND_BLOCK_CAP_BYTES` stays as the default
constant value and is re-used for the default.

Shared helpers in `src/application/read_resource.rs`:

```rust
pub(crate) fn window_end(start: u64, len: u64, max: usize) -> u64;
pub(crate) fn utf8_safe_end(bytes: &[u8], start: usize, proposed: usize) -> usize;
pub(crate) fn split_combined_window(
    stdout: &Bytes, stderr: &Bytes, start: u64, max: usize,
) -> (Bytes, Bytes, u64);
```

`window_end` returns `len` when `max == 0`, else `start.saturating_add(max as u64).min(len)`.
`utf8_safe_end` walks back at most three continuation bytes; it is applied to
`shell://`, `command://`, `serial://` and `forward://` (all text). `read_shell`
slices `start..end` and sets `cursor = end`. `read_command` uses
`split_combined_window` so stdout is served first and stderr takes the
remaining budget; `cursor = start + delivered`. `forward_events_tail` and
`try_serial_read` use `window_end` plus `utf8_safe_end`; the serial cursor
advances by the returned length.

`ReadResourceUseCase` gains a `max_read_bytes: usize` field set by `new` from
`resolve_resource_read_max_bytes()` plus a `pub const fn max_read_bytes(&self)
-> usize` getter; `read_resource_impl` passes `use_case.max_read_bytes()` to
`try_serial_read`, so one resolution serves both paths. `render_outcome` and
`render_command_body` take the value; `render_output_block` receives
`usize::MAX` when it is `0`, so the renderer never truncates a counted byte.
The command window is at most the cap, so per-stream truncation can no longer
drop bytes.

`OutputStreamPort` gains four defaulted methods:

```rust
async fn shell_len(&self, id: &ShellId) -> Result<u64, DomainError> {
    Ok(self.snapshot_shell(id).await?.stdout.len() as u64)
}
async fn command_len(&self, id: &CommandId) -> Result<u64, DomainError> {
    let s = self.snapshot_command(id).await?;
    Ok((s.stdout.len() + s.stderr.len()) as u64)
}
async fn snapshot_shell_window(&self, id: &ShellId, start: u64, max: usize)
    -> Result<OutputSnapshot, DomainError> { /* default: snapshot + slice_from */ }
async fn snapshot_command_window(&self, id: &CommandId, start: u64, max: usize)
    -> Result<OutputSnapshot, DomainError> { /* default: snapshot + split */ }
```

`read_shell` first resolves the total with `shell_len`, then `start` with
`resolve_start_offset`, then calls `snapshot_shell_window`; `read_command`
mirrors it with `command_len` and `snapshot_command_window`. Both `_len`
methods are O(1) in the production adapter and O(n) only in the default test
fakes. `RusshOutputAdapter` overrides the windowed methods with the chunk
traversal of D-5, so a read materializes only the window.
`OutputSnapshot.byte_cursor` stays the total length; the windowed methods set
`stdout`/`stderr` to the returned slices.

`compensate_truncation` in `legacy.rs` calls
`forwarder.forward_compensate_truncation(uri, bytes_dropped)` after its local
walk; `MemoryRegistry` implements the forwarder method with its existing
`compensate_truncation`. `serial/state.rs` gains
`compensate_peer_cursor(uri, dropped)` with `fetch_update`/saturating store,
called from `flush_serial_buffer` when bytes are dropped.

### 5. Zero-allocation hot maps (FR-017; D-4)

Both registries replace the tuple-keyed hot maps with one array per value
type, indexed by `ResourceKind::index()` (`const fn`, `COUNT = 7`):

```rust
type KindMap<V> = [DashMap<String, V>; ResourceKind::COUNT];
// initialised as std::array::from_fn(|_| DashMap::new());
// DashMap::new() is not const fn in dashmap 6.
```

Converted maps, both registries: `wakers`, `flush_now`, `bytes_since_flush`,
`sequence_counters`, `event_tails`. `debounce_tasks` keeps its tuple key
because it is cold. Lookup is `self.wakers[kind.index()].get(resource_id)`
with `String: Borrow<str>`; insert is
`.entry(resource_id.to_string())`. Removal is
`.remove(resource_id)`.

`SubscriberLaneAdapter` gains `inline_lanes: AtomicUsize`; `set_inline_push`
increments only on a `false -> true` swap and decrements on `true -> false`;
`remove_lane` decrements when the removed lane had `inline_push`. The bridge
exposes `has_inline_lanes()`. `MemoryRegistry::record_bytes_with_tail` loads
the bridge, checks `has_inline_lanes()` and only then calls `format_uri` and
`notify_lanes_inline`; the `Forward` event-tail append runs either way.

Warm-path allocation count: `poke`, `next_seq`, `record_bytes` and
`record_bytes_with_tail` perform zero heap allocations. A cold key allocates
one `String` on insert. The counting-allocator test warms the key first.

### 6. Inline coalescing (FR-018; D-4)

`InlineDispatch` becomes `Bytes`. `dispatch_inline_now` copies the producer
slice once and `try_send`s it. `run_inline_consumer` accumulates:

1. `recv().await` for the first window;
2. `try_recv()` until `pending.len() >= inline_max_bytes.max(1)` or the
   channel is empty;
3. when the channel is empty and `coalesce_ms > 0`, sleep `coalesce_ms` and
   drain again once;
4. snapshot the lanes, skip `!inline_push`, `paused` and `peer.is_none()`;
5. for each lane, `compose_inline_payload(lane, uri, &pending, inline_max)`
   (which mints `seq` with `fetch_add(fragments.len(), Release)` and advances
   `cursor` by `pending.len()`), then `ship_inline_fragments`.

`pending` is capped at `4 * inline_max_bytes.max(32 * 1024)`; the channel
stays `INLINE_DISPATCH_CHANNEL_CAP = 1024`, and a full channel drops the
newest window with the existing debug line. `coalesce_ms == 0` skips step 3.
`notify_lanes_inline_bytes` (async) stays immediate. The idle consumer reap
(`INLINE_CONSUMER_IDLE_CHECK = 30 s`) stays and also removes the
`inline_channels` entry.

### 7. Mux drain lifetime (FR-020, Q-9; D-4)

`ChannelMuxAdapter` gains `drain: OnceLock<JoinHandle<()>>`. `register_lane`
changes to `pub fn register_lane(self: &Arc<Self>, ...)` and calls
`spawn_drain_once()`, which spawns `drain_loop` at most once. The loop holds
`Weak<Self>`, uses cloned `waker`/`shutdown` handles for the parked wait, and
drops the upgraded `Arc` before parking:

```rust
let waker = Arc::clone(&self.waker);
let shutdown = self.shutdown.clone();
tokio::spawn(async move {
    loop {
        let idle = {
            let Some(mux) = weak.upgrade() else { return };
            if shutdown.is_cancelled() { return; }
            let lanes = mux.lane_snapshot();
            lanes.is_empty() || !mux.try_drain_round(&lanes).await
        }; // the upgraded Arc is dropped here, before the await below
        if idle {
            tokio::select! {
                biased;
                () = shutdown.cancelled() => return,
                () = waker.notified() => {}
            }
        }
    }
});
```

`Drop for ChannelMuxAdapter` runs `self.shutdown.cancel();
self.waker.notify_one();`, so the last external `Arc` dropping wakes the
parked task and it returns on the next poll. `forward` skips the outbound send
when no sink is installed and increments the mux counters. `channel_mux.rs`
adds
`pub fn spawn_outbound_consumer(rx: mpsc::Receiver<(SubId, LaneMsg)>)` that
spawns a discard loop exiting on `recv() == None`; production calls it from
`build_use_cases` after `install_outbound`. The consumer owns the receiver and
exits when the mux (and therefore the sender) drops. No `ProdWiring` shape
changes, so the callers and tests of `build_use_cases` stay unchanged.
`sub_stats`'s `queue_depth` still reads `LaneState`, which the mux does not
reach; the observability document states that it stays `0`.

### 8. Chunked producer buffers (FR-021, FR-022, Q-8; D-5)

A flat `Arc<[Bytes]>` is not enough: with `SHELL_FLUSH_THRESHOLD = 1`
(`russh_adapter.rs:1406`) an 80-byte frame at a 10 MiB cap would create up to
131,072 chunks, and cloning that slice per frame is still O(N) atomic bumps.
The layout therefore has frozen blocks plus one active tail. New private
module `src/adapters/ssh/internal/chunked.rs`:

```rust
const CHUNK_BLOCK_TARGET: usize = 32 * 1024;

pub(crate) struct ChunkedBytes {
    blocks: Arc<[Bytes]>, // frozen blocks, each exactly CHUNK_BLOCK_TARGET
    tail: Bytes,          // active tail, always < CHUNK_BLOCK_TARGET
    len: usize,
}

impl ChunkedBytes {
    pub(crate) fn new() -> Self;
    pub(crate) fn len(&self) -> usize;
    pub(crate) fn push(&mut self, chunk: Bytes, cap: usize) -> usize; // returns dropped
    pub(crate) fn slice_from(&self, start: u64, max: usize) -> Bytes;
    pub(crate) fn to_bytes(&self) -> Bytes;
    pub(crate) fn is_empty(&self) -> bool;
}
```

`push`:

1. If `tail.len() + chunk.len() < CHUNK_BLOCK_TARGET`, copy only
   `tail + chunk` into a fresh `Bytes` of that size (`< 32 KiB`); `blocks` is
   untouched, so no per-block refcount work.
2. Otherwise freeze: build a `Vec<Bytes>` with `blocks.len() + 2` capacity,
   extend it with `blocks.iter().cloned()`, push the old tail (when
   non-empty) and the new chunk, `Arc::from` it, and clear the tail. The
   pointer clone is O(block count), at most 10 MiB / 32 KiB = 320, and
   happens once per 32 KiB, so it is O(1) amortized per byte.
3. Evict from the front while `len > cap`: drop a whole block, or
   `Bytes::slice` the front block when the excess is smaller, then slice the
   tail. Return the dropped byte count.

`slice_from` walks `blocks` then `tail`, skips `start` and copies only the
requested `max` bytes into a `BytesMut`. `to_bytes` is `slice_from(0, len)`.
The writer is single-threaded; publication is one `ArcSwap::store`. A
snapshot clone is O(1) (`Arc` + `Bytes`).

`RingBuffer` (`internal/shell.rs`) becomes `{ data: ChunkedBytes }`;
`RunningShell.history` stays `Arc<ArcSwap<RingBuffer>>`. `flush_shell_buffer`
loads the snapshot, clones `data` (O(1)), pushes, and stores a fresh
`RingBuffer`; `produced_total` is incremented before eviction, and the
returned dropped count feeds `compensate_truncation`.
`OutputBuffer` (`internal/async_command.rs`) becomes
`{ stdout: ChunkedBytes, stderr: ChunkedBytes }`; `append_stdout_slice`
pushes. `publish_stdout`/`publish_stderr` store a new `OutputBuffer` with the
two values; the staging `Vec<u8>` is converted to `Bytes` once.

`RusshOutputAdapter` (`src/adapters/output_stream/russh_output.rs`) loads the
snapshot and calls `slice_from` for the windowed methods and `to_bytes` for
the full methods; `read_resource` uses the windowed methods (D-3).

`serial/state.rs` re-uses `ChunkedBytes` for `SerialPortState.history` and
`flush_serial_buffer`. The serial cap is enforced the same way; the dropped
byte count feeds `compensate_peer_cursor`.

### 9. Loom model (FR-022; D-5)

`tests/lockfree_invariants.rs` gains one `#[cfg(loom)]` model:

```rust
struct ChunkHistory { inner: loom::sync::Mutex<Arc<Vec<Arc<Vec<u8>>>>> }
```

One writer thread pushes a chunk then evicts to a 3-chunk cap; one reader
loads the snapshot. The reader asserts the chunks are fully formed, their
concatenation is a suffix of the produced stream and the total length never
exceeds the cap. `ArcSwap` itself is not loom-aware; the model mirrors the
single-writer store and the immutable snapshot, as the existing `RingHistory`
model does (`tests/lockfree_invariants.rs:50-117`).

### 10. Lock ordering (D-2, D-4)

The total order is:

```
debounce_tasks (entry write)
  -> subscribers (read)
  -> by_uri (read) -> lanes (read)
  -> wakeup maps (wakers, flush_now, bytes_since_flush; independent shards)
```

Rules that make it acyclic:

1. No function takes a map guard and then `debounce_tasks`. `insert_subscriber`
   and `unsubscribe_sync` release the `subscribers` shard before `ensure` /
   `release`.
2. `consumers_empty` runs under the entry and takes `subscribers` read, then
   the presence query takes `by_uri` read then `lanes` read.
3. `snapshot_lanes_for_uri` takes `by_uri` then `lanes` inside one closure;
   `remove_lane` takes `lanes` to completion, then `by_uri`; the two orders
   never overlap inside one guard.
4. `broadcast` collects the peer `Vec` under a `subscribers` read and drops
   the guard before awaiting.
5. `gc_closed_peers` and `collect_uris_for_peer` collect under an iterator
   and mutate after it ends.
6. `end_resource` holds no guard across `.await`: the lane snapshot, the peer
   snapshot and the map removals are separate synchronous steps.
7. `inline_channels` is independent: `get`/`entry` on the producer, `remove_if`
   on the consumer, no other map held.
8. `peer_progress` and `sub_progress` are iterated/removed with no other guard.
9. `sequence_counters`, `event_tails` and `bytes_since_flush` are independent
   shards; their relative order is free because none calls back into the
   registry.

| Path | Guards held | Released before |
| --- | --- | --- |
| `ensure_debouncer` | entry; consumer read; wakeup entries | `entry.insert` |
| `release_if_idle_uri` | entry; consumer read | `occupied.remove` |
| `force_stop_uri` | entry | `occupied.remove` |
| `remove_debouncer` | entry (passed) + three removals | caller removes entry |
| `unsubscribe_sync` | `subscribers.get_mut` inside `is_some_and` | `remove`, then release |
| `insert_subscriber` | `subscribers` write | returns; caller ensures |
| `broadcast` | `subscribers` read | collected `Vec` |
| `finish_resource` | none across awaits | each step |
| `snapshot_lanes_for_uri` | `by_uri` read, `lanes` read | returns |
| `remove_lane` | `lanes` write, then `by_uri` write | sequential |
| `reaper` | `lanes` iter, collected | before `close_lane` |
| `gc_closed_lanes` | `lanes` iter, collected | before close |
| `record_bytes` / `poke` | one wakeup shard | before notify |
| `enqueue_dispatch` | `inline_channels` read | before `try_send` |

### 11. Failure modes

- `end_resource` outside a runtime: `tokio::spawn` panics; every caller is in
  the runtime. Tests call it from `#[tokio::test]`.
- The end task is best-effort: a failed final notify or close is logged at
  `debug` and the cleanup continues.
- A terminal that races a new open on the same URI: the new lane is closed
  too; ids are UUIDv7 and never reused, so this is the same resource.
- A double terminal: the second snapshot is clean, the lane list is empty and
  the removals are idempotent.
- The reaper upgrade fails: the task returns, no panic.
- The inline consumer sees a closed channel: it exits and removes its map
  entry; a later producer recreates it.
- A `try_recv` empty after the sleep: the window ships with what it has.
- A chunk larger than the cap: `push` keeps its tail and reports the dropped
  bytes to the caller.
- `ArcSwap::load` during a store: the reader gets the old or the new snapshot.

### 12. Tests

Every wait is bounded (`tokio::time::timeout` or a 4 s deadline at 20 ms).
Fixtures use fixed timestamps. The tests are the acceptance set of `spec.md`;
the fate table of `research.md` §8 governs adaptation. No test under
`src/adapters/` imports `crate::application`; the cascade tests stay in the
application modules.

The allocation test lives in `tests/allocation_free_fast_path.rs` with a
counting `#[global_allocator]`; it warms one resource, then asserts zero
allocations for `record_bytes_with_tail`, `next_seq` and `poke`. It runs in
its own test binary so the counter is not shared.

### 13. Documents

`session.md` gets a "Repaired in feature 009" mark on every defect of
`research.md` §1 and the end-repro/patch rows. `doc/arch/functional/functional.md`
F8 gains the terminal, lifetime, cap and idle rows.
`doc/arch/observability/observability.md` corrects the metrics table: the mux
drain now runs, `bytes_sent` moves, `queue_depth` stays `0` (the mux cannot
reach the lane atomics), and the terminal cleanup removes the maps. `docs/CONFIGURATION.md` and `CHANGELOG.md` gain the three
variables and the behavior change. No tool catalogue file changes.

### 14. Gate

The verification plan below, one cargo invocation at a time, dev profile,
`--test-threads num-cpus`, no `--release`. `cargo audit` is expected to exit 1
on the pre-existing `RUSTSEC-2026-0543`; any additional advisory is explained
before the next step.

## Decisions

### D-1 Pacing

`FlushState` with `bytes`/`dirty`; `Release`/`AcqRel`/`Relaxed` as in §1; a
nested `select!` in the `waker` arm; a local cooldown clock; `0` disables the
cooldown. Both registries share the module.

### D-2 End link, reaper and GC

`ProducerForwarder` carries the end and compensation for adapters;
`LaneNotifierBridge` carries the lane close and the closed-peer scan; the new
`ResourceEndSink` port carries the end for application callers. Weak registry
in the close sink, short-lived `Arc<MemoryRegistry>` in the end task, `Weak`
in the reaper and the mux drain, `CancellationToken` on both for immediate
exit. `end_resource` uses `Handle::try_current`; `finish_resource` is public
for deterministic tests. `ForwardRecord` carries `forward_id`. §2 lists every
call site. No adapter imports `crate::application` and no application module
imports `crate::adapters`.

### D-3 Read cap

`resolve_resource_read_max_bytes` with `0` disable; one shared UTF-8-safe
window helper; the cap is applied in the use case and the serial
short-circuit; the renderer receives the same value and never truncates a
counted byte. Windowed `OutputStreamPort` methods keep a read O(window).

### D-4 Zero allocation, coalescing, cleanup and mux

Per-kind arrays indexed by `ResourceKind::index()` for the five hot maps; the
`inline_lanes` atomic gate; the coalescing consumer mints at flush time; the
mux drain holds `Weak` and exits on drop; the outbound consumer exits when the
sender drops; the reaper exits on upgrade failure.

### D-5 Buffers

`ChunkedBytes` with frozen 32 KiB `blocks` plus a `< 32 KiB` `tail` behind the
existing `ArcSwap`; a small append copies only the tail, a freeze happens once
per 32 KiB, eviction drops or slices the front block, reads copy O(window);
one loom model. A flat `Arc<[Bytes]>` is rejected because 80-byte frames
would make it O(131k) per append.

### D-6 Lock order

The order of §10 is the only order. A new accessor that needs two maps must
follow it or collect and drop.

### D-7 Map cleanup

`release_if_idle_uri` keeps `sequence_counters` and `event_tails` (008 stays
green); `force_stop_uri` + `remove_resource_state` remove everything. The
`bytes_since_flush` field name stays.

### D-8 Tests

The `spec.md` acceptance names are the contract. The allocation test binary is
separate. The two cascade tests and the two sync inline tests are adapted and
renamed; `per_resource_maps_keep_the_sequence_and_tail_after_a_stop` stays
unchanged.

### D-9 Documents

Only the four documents of §13 change; the catalogue is frozen.

## File Map

| File | Requirement |
| --- | --- |
| `src/adapters/subscription/flush_state.rs` (new) | FR-001 to FR-004 |
| `src/adapters/subscription/mod.rs` | module registration |
| `src/adapters/subscription/memory_registry.rs` | FR-001 to FR-005, FR-011, FR-012, FR-016 to FR-019 (gate, end, maps, GC, tests) |
| `src/adapters/subscription/legacy.rs` | FR-001 to FR-005, FR-011, FR-016 (parity, end, compensation, GC tick) |
| `src/adapters/subscription/subscriber_lane.rs` | FR-010, FR-013, FR-017, FR-019 (reaper, counter, peer close) |
| `src/adapters/subscription/lane_bridge.rs` | FR-005, FR-011, FR-013, FR-018 (close_lanes, gc, coalescing) |
| `src/adapters/subscription/channel_mux.rs` | FR-020 (drain lifetime, outbound consumer) |
| `src/ports/notifier.rs` | FR-005, FR-011, FR-016 (port methods) |
| `src/ports/resource_end.rs` (new) | FR-005, FR-006, FR-009 (application-facing end port) |
| `src/ports/mod.rs` | module registration |
| `src/ports/subscriber_registry.rs` | FR-017 (`ResourceKind::index`) |
| `src/composition/resource_end.rs` (new) | FR-005, FR-006, FR-009 (the `ResourceEndSink` impl) |
| `src/adapters/ssh/internal/client.rs` | FR-005, FR-021 (terminal end, chunked publish) |
| `src/adapters/ssh/internal/async_command.rs` | FR-021, FR-022 (chunked output) |
| `src/adapters/ssh/internal/shell.rs` | FR-021, FR-022 (chunked history, activity) |
| `src/adapters/ssh/internal/chunked.rs` (new) | FR-021, FR-022 |
| `src/adapters/ssh/russh_adapter.rs` | FR-005, FR-007, FR-021 (terminal end, EOF, forward id) |
| `src/adapters/sftp/internal/sftp.rs` | FR-005 (transfer terminal) |
| `src/adapters/serial/state.rs` | FR-005, FR-008, FR-016, FR-021 (end, compensation, chunks) |
| `src/adapters/output_stream/russh_output.rs` | FR-014, FR-015, FR-021 (windowed snapshots) |
| `src/application/read_resource.rs` | FR-014, FR-015 (cap, helpers) |
| `src/application/close_shell.rs`, `execute_command.rs`, `cancel_command.rs` | FR-005 (terminal calls; adapters already reach the singleton) |
| `src/application/disconnect_session.rs`, `disconnect_agent.rs` | FR-005, FR-006 (health lane, `ResourceEndSink`) |
| `src/application/rsync_sync.rs` | FR-009 (terminal event through `ResourceEndSink`) |
| `src/infra/mcp/resource_handlers.rs` | FR-014, FR-015 (cap flow, render) |
| `src/infra/mcp/args/*`, `render/subscription.rs` | FR-010 (lifetime echo stays) |
| `src/adapters/config/internal/mod.rs` | FR-004, FR-014, FR-018 (three resolvers) |
| `src/composition/prod.rs` | FR-013, FR-020 (end wiring, mux consumer) |
| `tests/allocation_free_fast_path.rs` (new) | FR-017 |
| `tests/lockfree_invariants.rs` | FR-022 |
| `tests/property/ringbuffer.rs`, `src/domain/ringbuffer.rs` | FR-022 |
| `tests/chaos_inline_push.rs`, `tests/v5_smoke.rs` | FR-018 |
| `session.md`, `doc/arch/functional/functional.md`, `doc/arch/observability/observability.md`, `docs/CONFIGURATION.md`, `CHANGELOG.md` | D-9 |

## Verification Plan

| # | Command | Expected |
| --- | --- | --- |
| 1 | `cargo fmt --all -- --check` | exit 0 |
| 2 | `cargo check --all-features --all-targets` | exit 0, 0 warnings |
| 3 | `cargo clippy --all-features -- -D warnings` | exit 0 |
| 4 | `cargo build --bins` | exit 0 |
| 5 | `cargo build --no-default-features --target-dir target/no-default-features` | exit 0 |
| 6 | `cargo nextest run --test-threads num-cpus --lib` | all pass; floor = base + new |
| 7 | `cargo nextest run --test-threads num-cpus --tests --features test-fixtures` | all pass; floor = base + new |
| 8 | `cargo audit` | exit 1, only `RUSTSEC-2026-0543` |
| 9 | `make tools-export-check` | both `unchanged` |
| 10 | `scripts/test_http.py` | 15 passed |
| 11 | `scripts/test_transfer_progress.py` | 1 passed, 1 skipped |
| 12 | `scripts/test_v7_rsync_http.py` | 10 passed |
| 13 | `scripts/test_v47_subscriptions.py` | 20 passed |
| 14 | `scripts/test_v47_idempotency.py` | 9 passed |
| 15 | `scripts/test_v5_adversarial.py` | 63 passed |
| 16 | `scripts/test_v51_flush_bytes.py` | 1 passed |
| 17 | `speckit validate` | exit 0, 0 errors, 0 warnings |

The base floors are the feature-008 totals: 2174 lib and 2349 with
integration. This feature adds tests and removes none; the exact new count is
the number of names in `spec.md` plus the adapted rows.

Requirement map:

| Requirement | Proof |
| --- | --- |
| FR-001, FR-002, FR-003, FR-004 | `memory_registry`/`legacy` dirty-gate, stale-permit, zero-threshold and cooldown tests; Python S13-S15, S20 |
| FR-005, FR-007, FR-008, FR-009 | terminal tests per path in §2; end-repro adaptation |
| FR-006 | two cascade tests (health lane) |
| FR-010 | reaper tests (grace, TTL, activity, zero) |
| FR-011 | GC tests |
| FR-012 | double-terminal and two race tests |
| FR-013 | release test plus the text import check |
| FR-014, FR-015 | cap, pagination, UTF-8 and command-render tests; Python S1, S7, S11, S12, S19; `test_resources.py` |
| FR-016 | compensation forwarding, wrap and serial tests |
| FR-017 | allocation test and counter test |
| FR-018 | coalescing, order and byte-count tests |
| FR-019 | map cleanup, consumer-stop split, post-terminal read |
| FR-020 | replay and task-lifetime tests |
| FR-021, FR-022 | chunked unit, property and loom tests; `russh_output` tests |
| FR-023 | `make tools-export-check`; diff checks |
| FR-024 | gate, validate, corpus |
| NFR-001 to NFR-005 | probe runs recorded in `research.md` |
| NFR-006 | allocation test |
| NFR-007 | clippy plus the state-type review |
| NFR-008, NFR-009 | map cleanup and task-lifetime tests |
| NFR-010, NFR-011 | command list and language check |

## Constitution

- **D-01 spec first** — the change follows the clarified specification.
- **D-03/P-01 layering** — the end crosses `ProducerForwarder` and
  `LaneNotifierBridge` for adapters, and `ResourceEndSink` for application;
  no adapter imports `crate::application` and no application module imports
  `crate::adapters`.
- **D-05 calisthenics** — one `FlushState`, one window helper, one chunk type.
- **D-06 FQCN** — new imports use `crate::…`.
- **D-07 lints** — no lint disabled; only the standard test-module attribute.
- **D-08/P-03 fail loud** — production stays panic-free.
- **D-11 stable contracts** — no wire change.
- **D-12 small changes** — one feature, one revertible patch.
- **P-02 lock-free** — `ArcSwap`, `DashMap`, atomics and channels only; the
  loom model ships.
- **P-04/P-05 frozen wire** — catalogue untouched; three opt-out variables.
- **P-06 gate** — the verification plan is the gate.
- **P-07 dev profile** — no release build.

## Rollback

Revert the feature as one patch. The new modules (`flush_state.rs`,
`chunked.rs`), the two new tests, the port methods and the three resolvers go
with it. The map type change is mechanical; the field names are unchanged.
`cargo nextest run --lib` is the first check after the revert.

## Open Decisions

Q-1 to Q-12 are answered; Q-3, Q-8 and Q-9 are settled by D-3, D-5 and D-4.
The owner-review items stay: the five-area split, the boundary and the
out-of-scope defects recorded in `session.md`.
