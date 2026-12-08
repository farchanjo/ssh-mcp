---
name: tokio-concurrency
description: How ssh-mcp uses tokio and lock-free state - task spawning and cancellation tokens, biased select ordering, bounded channels and lag policies, broadcast Lagged handling, time through the Clock port, DashMap guard rules and acquisition order, ArcSwap, atomics orderings, the CAS lifecycle, backon retry - with templates and known pitfalls. Use when touching async code, channels, timers or shared state.
---
# tokio and lock-free concurrency in ssh-mcp

Rules: `.claude/rules/code-quality.md` (P-02). Deep reference:
`docs/DEVELOPMENT.md` ("Lock-free invariants", "Patterns by structure",
"Acquisition order", "Channel sizing and recovery", "When you must add a new
lock-free state"), ADRs 0003 (lifecycle), 0004 (mux fairness), 0006
(backpressure). Where the docs and the code disagree, the code wins (drift list below).

## Tasks and cancellation

- `tokio::spawn` and keep the `JoinHandle` in the owning struct
  (`src/adapters/rsync/wire/mod.rs`). `JoinSet` only in
  `src/adapters/capability/registry.rs`; `spawn_blocking` only for CPU-heavy
  rsync receive (`src/adapters/rsync/wire/receiver.rs`).
- Background loop that must not keep its owner alive: spawn once into a
  `OnceLock<JoinHandle>` via `Handle::try_current()` and hold only a `Weak`
  (`src/adapters/subscription/channel_mux.rs`).
- Cancellation is `tokio_util::sync::CancellationToken`, one per resource in
  its running state (`RunningShell.cancel_token`, `src/adapters/serial/state.rs`).
- Abort: remove the `JoinHandle` from its `DashMap`, then `.abort()`
  (`src/adapters/subscription/memory_registry.rs`).
- Shutdown order (daemon): cancel token, drain with grace
  (`SSH_GRACE_HARD_TIMEOUT_S`), abort helpers, `handle.shutdown()`
  (`src/composition/embed.rs`, `src/embed/signals.rs` for SIGTERM/SIGINT/SIGHUP).
- `select!`: `biased;` with the cancel branch first, then timers, then I/O
  (`src/adapters/ssh/internal/client.rs`, `src/adapters/ssh/russh_adapter.rs`).
  On cancel, drain: `rx.close()` then loop `try_recv` (`src/embed/event_mux.rs`).
- Every `loop` has a cancel branch or a `break` (`infinite_loop` is forbidden).

## Channels

| Kind | Use | Capacity |
|---|---|---|
| `broadcast` | per-resource output fan-out (shell, command) | `SSH_SHELL_BROADCAST_CAP` / `SSH_COMMAND_BROADCAST_CAP`, default 1024 |
| `mpsc` (always bounded) | lane 1024, mux outbound 8192, shell input 64, serial write 64, rsync lane 256, inline dispatch 1024 | no `unbounded_channel` anywhere |
| `watch` | terminal status of a command or transfer | |
| `Notify` | wakers (mux, debouncer, grace timer) | `notify_one` |
| `OnceCell` | write-once exit code and error | |

- Producers on hot or sync paths use `try_send` and branch on
  `TrySendError::Full`/`Closed` per `LagPolicy`
  (`src/adapters/subscription/subscriber_lane.rs`). Heartbeats drop when full.
  Consumer-side mux uses `send().await`.
- A `broadcast` receiver must handle `RecvError::Lagged`: re-read the
  authoritative atomic counter (`src/adapters/sftp/russh_sftp_adapter.rs`) or
  trace and continue (`src/infra/mcp/leak_warn_bridge.rs`).

## Time

- Read time through `ClockPort { utc_now, instant_now }`; tests use `FakeClock`.
  Known leftovers calling the system clock directly exist in
  `src/application/cancel_command.rs`, `get_command_output.rs` and `now_ms()`
  helpers; do not add more.
- `interval`: set `MissedTickBehavior::Skip` and consume the first tick
  (`src/adapters/subscription/memory_registry.rs`).
- Debouncer: biased `select!` over flush-now, waker, force-flush, keepalive;
  64 KiB byte threshold forces a flush.
- Grace timer: sleeps at most 250 ms per loop against a `Notify`
  (`src/adapters/lifecycle/refcount.rs`, `POLL_CADENCE`).
- Wrap whole operations in `tokio::time::timeout` (connect, 2 min rsync session).

## Shared state

- `DashMap`: snapshot into a `Vec`, drop the guard, then `.await`. Never await
  with a guard alive; never take a lower-ranked map while holding a higher one
  (15-rank order in `docs/DEVELOPMENT.md` "Acquisition order").
- `ArcSwap`: single writer does `load_full`, clone, `store`; `rcu` when writers
  race. Optional sink as `ArcSwap<Option<Sender>>`.
- Atomics: stats counters `Relaxed`; lifecycle state `Acquire`/`Release`/`AcqRel`.
- Lifecycle CAS (`src/adapters/lifecycle/refcount.rs`): `AtomicU8` state
  `Owned -> Observed -> Releasing -> Closed`, `compare_exchange(AcqRel, Acquire)`,
  re-check after CAS for TOCTOU; grace timer wins `Releasing -> Closed` by CAS.
- Refcount cascade (`src/adapters/lifecycle/cascade.rs`): `fetch_sub(AcqRel)`,
  treat `prev == 0` as underflow and compensate; terminal hook guarded by a
  CAS `Active -> Reaped`.
- Owned writer: one task owns the SSH `ChannelWriter`, fed by `mpsc`; no lock.
- Remaining `tokio::sync::Mutex` only wraps receivers (`LaneDrain.rx`,
  lane `fallback_rx`, rsync `rx`/`join`). `std::sync::Mutex` only in fakes and
  tests. A new `Mutex` needs a design note first (`docs/DEVELOPMENT.md`).
- A change to hot-path atomics or `ArcSwap` ships a loom invariant (`testing` skill).

## Retry

`backon` only for SSH connect (`src/adapters/ssh/internal/client.rs`):
`ExponentialBuilder` (min delay, 10 s max, max times, jitter),
`.retry().when(is_retryable_error).notify(warn)`. Auth errors never retry.

## Known pitfalls and drift

- A non-biased `select!` whose cancel branch wins can drop buffered events
  (`src/embed/event_mux.rs`, `src/adapters/ssh/internal/client.rs`).
- `LagPolicy::DropOldest` actually drops the newest and emits a `Lagged`
  marker (BUG #19, `src/adapters/subscription/subscriber_lane.rs`).
- `remove_debouncer` holds rank 11 while touching rank 10, intentionally
  (comment in `src/adapters/subscription/memory_registry.rs`).
- Doc drift: `SessionLifecycle` in docs lists `idle_until_ms` and an `ArcSwap`
  policy; code has `SessionEntry { active_refs, state }`. Docs say CAS
  `Acquire/Acquire`, code uses `AcqRel/Acquire`. ADR 0003 says the grace
  `JoinHandle` is aborted; the task is detached. `channel_permits` semaphore is
  absent; `SSH_BP_BLOCK_TIMEOUT_MS` is resolved but unused.

## Templates

| Need | Copy |
|---|---|
| Cancellable owned-writer task | `src/adapters/ssh/russh_adapter.rs` (shell writer) |
| Background loop with `Weak`, spawn-once, cancel | `src/adapters/subscription/channel_mux.rs` |
| CAS state machine | `src/adapters/lifecycle/refcount.rs` |
| Deadline timer on `Notify` and the clock port | `src/adapters/lifecycle/refcount.rs` |
| Refcount cascade | `src/adapters/lifecycle/cascade.rs` |
| Debouncer | `src/adapters/subscription/memory_registry.rs` |
| Lag-policy dispatch | `src/adapters/subscription/subscriber_lane.rs` |
| `Lagged` consumer | `src/infra/mcp/leak_warn_bridge.rs` |
| Signals and drain | `src/embed/signals.rs`, `src/composition/embed.rs` |
