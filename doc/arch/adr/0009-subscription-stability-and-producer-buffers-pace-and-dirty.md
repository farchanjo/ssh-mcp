---
status: proposed
date: 2026-11-30
deciders: [Fabricio Archanjo]
consulted: []
informed: []
---

# Subscription Stability and Producer Buffers

## Context and Problem Statement

Related decisions: the debouncer consumer lifetime is ADR 0008, the lane and
`SubId` are ADR 0004's, the pause gate is ADR 0005's, the backpressure
policies are ADR 0006's, the inline-push capability is ADR 0012's and the
serial transport is ADR 0009's. This ADR changes no tool, argument, response
key or notification method; it adds three environment variables and repairs
five mechanisms.

A Claude Code session that uses `sub` hangs at 100% CPU and grows without
bound. The verified causes are:

- the debouncer fires a force-flush tick every 5 s and a keepalive tick every
  30 s with no dirty state and zero pending bytes, and after the resource
  ended (`src/adapters/subscription/memory_registry.rs:1024-1039`;
  `src/adapters/subscription/legacy.rs:580-595`); a byte-count-only gate
  would silence the `poke`-only producers (`client.rs:1144-1150`;
  `sftp.rs:808`, `:830`, `:852`) and the `SSH_NOTIFY_FLUSH_BYTES=0` path
  (`memory_registry.rs:766-768`);
- no terminal path flushes, closes lanes, drops peers or stops the task
  (`src/adapters/ssh/internal/client.rs:1054-1150`;
  `src/adapters/ssh/russh_adapter.rs:784-818`, `:1498-1527`;
  `src/adapters/sftp/internal/sftp.rs:780-854`;
  `src/adapters/serial/state.rs:399-406`, `:573-629`;
  `src/application/rsync_sync.rs:754-813`), the two disconnect cascades spare
  `session://<id>/health` (`src/application/disconnect_session.rs:175-188`;
  `src/application/disconnect_agent.rs:176-189`), the stored
  `SubscriptionLifetime` is never enforced
  (`src/adapters/subscription/subscriber_lane.rs:156`) and peer GC never
  reaches the hexagonal registry or a closed-peer lane
  (`src/adapters/subscription/legacy.rs:663-675`);
- one `resources/read` returns up to 10 MiB uncapped
  (`src/application/read_resource.rs:484-517`;
  `src/infra/mcp/resource_handlers.rs:409-447`, `:697-708`), the command
  renderer truncates to a separate hardcoded 64 KiB
  (`resource_handlers.rs:393`, `:742-758`) after the cursor already advanced,
  and `compensate_truncation` never reaches the hexagonal cursors
  (`legacy.rs:372-384`), so `?cursor=auto` stalls at zero after a wrap;
- `record_bytes_with_tail` allocates per packet with no inline lane
  (`memory_registry.rs:792-823`), the inline path sends one notification per
  write (`lane_bridge.rs:377-386`; 10,032 notifications and 428 MB of JSON in
  5 s on `dd`), and six per-resource maps have no terminal removal path
  (`memory_registry.rs:134-156`; `legacy.rs:148`);
- the command and shell producers rebuild the whole buffer per publish
  (`client.rs:1054-1122`; `russh_adapter.rs:1574-1623`; 98%-107% and 36.3%
  CPU, +70 MB RSS on the probes).

Every line is read from the worktree of commit `5f10e3c` and recorded in
`doc/arch/sdd/009-subscription-stability-and-producer-buffers-pace-and-dirty/research.md`.
The reproduction tests are **not in the tree**; they live at
`/var/tmp/ssh-mcp/sub-repro.patch` and `/var/tmp/ssh-mcp/end-repro.patch`.

## Decision Drivers

- An idle subscription must not burn CPU; one notification per keepalive is
  the ceiling.
- One pending byte window must produce one notification, not two.
- A terminal resource must release its lanes, peers, task and maps; open/end
  churn must not exhaust `SSH_MAX_SUBS_PER_URI` or `SSH_MAX_SUBS_TOTAL`.
- `auto_close` and `lease` must do what the frozen tool description says.
- One `resources/read` must be bounded, and `?cursor=auto` must page a wrapped
  ring without skipping or freezing.
- A producer publish must copy only new bytes; the snapshot must share the
  old ones.
- P-01: no adapter imports `crate::application` and an adapter does not call
  another adapter directly; the link crosses a port or a composition sink.
- P-02: no `Mutex` or `RwLock` in a hot-path state type; `ArcSwap`, atomics
  and channels only. A change that touches the atomics ships a loom invariant.
- P-03: production code stays panic-free.
- P-04/P-05: the wire stays byte-identical and additions are opt-in; only
  three environment variables are added (`SSH_NOTIFY_FLUSH_NOW_MIN_MS`,
  `SSH_RESOURCE_READ_MAX_BYTES`, `SSH_INLINE_PUSH_COALESCE_MS`), each with a
  `0` escape.
- Feature 005 measured that an adapter-owned strong sink retains the adapter
  (`doc/arch/sdd/005-subscription-pause-delivery/research.md:46-70`;
  `src/adapters/subscription/lane_bridge.rs:1275-1290`), so the new link must
  keep one side weak.

## Considered Options

- **Option A — one feature over the five measured areas, with the end link on
  the existing `ProducerForwarder` port and the lane close on the existing
  `LaneNotifierBridge`.** The forwarder is already installed on every producer
  path (`src/composition/prod.rs:537-539`); it gains a defaulted
  `forward_compensate_truncation` and a `forward_resource_end`. The end task
  runs on the registry, broadcasts the final window, closes the lanes through
  the bridge, drops the peers, stops the task and removes the maps. The
  lifetime reaper and the mux drain are adapter-local tasks with a cancelled
  token. The buffers become a chunk list behind the existing `ArcSwap`.
- **Option B — five features, one per area.** Each is reviewable alone, but
  the terminal path needs both the pacing change and the buffer change to be
  provable (a terminal flush reads the pending counter and the snapshot), and
  the read cap needs the compensation fix to be safe after a wrap. Five
  branches would rebase over the same files.
- **Option C — one new `ports` trait for the resource end.** Cleaner
  vocabulary than a forwarder method, at the cost of a trait, an implementor
  and another wiring step, while the call still originates in an adapter.
- **Option D — keep the full-buffer `ArcSwap` and only move the copy off the
  hot task with a `spawn_blocking` copy.** Cheap to write, but the copy is
  still O(buffer) per publish and the allocation churn stays.
- **Option E — bound the debouncer by dropping it entirely and notifying per
  write.** Removes the cadence but restores the per-write notification storm
  for every host, including the default opt-out host.

## Decision Outcome

Chosen option: **Option A**, with the mechanism details left to `plan.md`.
The five areas are one feature because the terminal path, the read cap and the
compensation fix share the same per-resource state and the same tests; Option
B would rebase five branches over the same files. Option C is recorded as the
fallback if the plan finds the forwarder method too broad. Option D does not
meet NFR-001/NFR-002. Option E does not meet the default opt-out wire.

The behavior is fixed by `spec.md` FR-001 to FR-024 and NFR-001 to NFR-011.
`plan.md` settles the mechanisms:

- **Q-3 (cap site)** — one shared UTF-8-safe window helper in
  `application::read_resource`, applied to shell, command, forward and serial;
  the resolved cap also feeds `render_command_body`, so the renderer never
  drops a counted byte and `0` disables truncation.
- **Q-8 (chunk shape)** — a private `ChunkedBytes` behind the existing
  `ArcSwap`: frozen 32 KiB blocks plus a `< 32 KiB` tail, so a small append
  copies only the tail and a freeze is O(1) amortized; front-block eviction,
  O(window) reads and one loom model.
- **Q-9 (mux drain)** — the drain holds `Weak<ChannelMuxAdapter>` and exits on
  upgrade failure; an outbound consumer owns the receiver and exits when the
  sender drops.
- **Hot maps** — per-kind arrays indexed by `ResourceKind::index()` so a warm
  `poke`, `next_seq`, `record_bytes` or `record_bytes_with_tail` allocates
  nothing.
- **Reaper** — one task per lane adapter, `Weak`-held, 250 ms tick, exit on
  upgrade failure; activity is delivery or read-cursor advance.

Two details are fixed here rather than left to the plan. First, delivery is
gated on a per-resource lock-free `dirty: AtomicBool` set by both `poke()` and
`record_bytes()`, cleared with the counter in `broadcast_and_reset`, and
tested as `dirty || bytes > 0`; a byte-count-only gate would silence
poke-only producers and the threshold-0 path. Second, the resolved
`SSH_RESOURCE_READ_MAX_BYTES` replaces the separate hardcoded 64 KiB command
render cap, so the renderer never drops a byte the cursor counted; `0` means
no truncation.

### Consequences

- Good: an idle subscription stops consuming CPU and the force-flush storm
  disappears; a terminal resource releases its state; a read is bounded and a
  wrapped ring pages; the producer copy is proportional to the new bytes.
- Good: no wire artifact moves and the three new variables have a `0` escape.
- Bad: a read of a still-present terminal row restarts at cursor `0` and
  reports `last_seq = 0` (accepted risk AR-1).
- Bad: an inline notification can be delayed by the coalescing window
  (accepted risk AR-3).
- Bad: the buffer snapshot type changes, so the public `RingBuffer` and
  `OutputBuffer` field access changes and the property tests adapt.
- Bad: the reaper and the mux drain are two more tasks; both must be bounded
  and cancelled on drop (NFR-009).
