---
id: 01a22de3-2259-7721-a2f6-428881514a6f
number: 009
slug: subscription-stability-and-producer-buffers-pace-and-dirty
status: implemented
created_at: 2026-11-30T19:16:29.913584555Z
---
# Feature Specification: Subscription Stability and Producer Buffers

Feature: 009-subscription-stability-and-producer-buffers-pace-and-dirty
Created: 2026-11-30

A host that uses `sub` (`sub_open`, `sub_*`, `resources/subscribe`,
`resources/read`) hangs at 100% CPU and grows without bound. The cause is not
one defect. Five independent mechanisms feed each other:

1. The per-resource debouncer fires a force-flush tick every 5 s and a
   keepalive tick every 30 s **unconditionally**, including with zero new bytes
   and after the resource has ended
   (`src/adapters/subscription/memory_registry.rs:1034-1039`,
   `src/adapters/subscription/legacy.rs:590-595`). A threshold crossing that
   lands inside a debounce sleep is delivered as a second, empty notification
   in the same millisecond (`memory_registry.rs:1024-1033`), and the
   `flush_now` arm has no cooldown at all (`:1024-1029`).
2. No terminal path flushes pending bytes, closes lanes, drops peer
   subscriptions or stops the debouncer: command completion, failure, cancel
   and timeout (`src/adapters/ssh/internal/client.rs:1054-1150`), shell close
   (`src/adapters/ssh/russh_adapter.rs:784-818`), remote EOF (`:1498-1527`),
   transfer terminal (`src/adapters/sftp/internal/sftp.rs:780-854`), serial
   close and reader EOF (`src/adapters/serial/state.rs:399-406`,
   `:573-629`) and rsync terminal (`src/application/rsync_sync.rs:754-813`)
   all leave the lane, the peer subscription, the task and the per-resource
   maps alive. `ssh_disconnect` and `ssh_disconnect_agent` spare
   `session://<id>/health` and its debouncer
   (`src/application/disconnect_session.rs:175-188`,
   `src/application/disconnect_agent.rs:176-189`). The stored
   `SubscriptionLifetime::AutoClose` and `::Lease`
   (`src/adapters/subscription/subscriber_lane.rs:156`) are never enforced,
   and the peer GC prunes only the legacy registry and the `PeerTable`
   (`src/adapters/subscription/legacy.rs:663-675`), never
   `MemoryRegistry::gc_closed_peers` (`memory_registry.rs:883-898`) and never
   a closed-peer lane.
3. A single `resources/read` on `shell://<id>/output` returns the whole ring,
   up to 10,485,760 bytes, in one JSON-RPC line
   (`src/application/read_resource.rs:484-517`;
   `src/infra/mcp/resource_handlers.rs:697-708`), and the serial short-circuit
   does the same (`resource_handlers.rs:409-447`). The renderer truncates a
   command block to 64 KiB (`:393`, `:742-758`) while the cursor has already
   advanced over every delivered byte. `compensate_truncation` updates only
   the legacy singleton (`legacy.rs:372-384`; callers
   `client.rs:1068`, `:1105`, `russh_adapter.rs:1618-1620`) and never the
   `MemoryRegistry` cursors, so after the 10 MiB ring wraps a
   `?cursor=auto` reader stays clamped at the tail and receives `0` bytes
   forever.
4. Every producer packet pays `format_uri` plus a lane `Vec` even when no
   lane opted into inline push (`memory_registry.rs:792-823`;
   `lane_bridge.rs:259-281`). When a lane did opt in, the synchronous path
   sends one `notifications/ssh/output` per producer write: 10,032
   notifications and 428 MB of JSON in 5 s on `dd`
   (`lane_bridge.rs:377-386`). `peer_progress`, `sub_progress`,
   `bytes_since_flush`, `sequence_counters`, `event_tails` and
   `SUBSCRIPTION_REGISTRY::sequence_counters` are never removed when the
   resource ends (`memory_registry.rs:134-156`, `legacy.rs:148`). Production
   never drains the lane mpsc; `sub_replay` enqueues into a queue nothing
   reads (`subscriber_lane.rs:861-888`; `prod.rs:340-341`).
5. The producer rolling buffers are rebuilt in full on every publish.
   `publish_stdout` / `publish_stderr` clone the whole command buffer every
   8 KiB (`client.rs:1054-1088`, `:1091-1122`; 98%-107% CPU on a 5 s `dd`).
   `flush_shell_buffer` copies and drains the whole 10 MiB history on every
   SSH packet (`russh_adapter.rs:1396-1406`, `:1574-1623`; 36.3% CPU for
   40 KB/s of 80-byte lines and +70 MB RSS), and `flush_serial_buffer`
   repeats the pattern (`serial/state.rs:635-651`).

Every fact above is read from the worktree of commit `5f10e3c` and recorded
with its line in `research.md`. The reproduction tests for the lifetime, the
terminal paths and the buffer copies are **not in the tree**; they are kept at
`/var/tmp/ssh-mcp/sub-repro.patch` with `/var/tmp/ssh-mcp/sub-repro-run.log`.
The debouncer-end reproductions are at `/var/tmp/ssh-mcp/end-repro.patch`.

## Why

- A Claude Code session that opens one `sub` on a shell saturates a core with
  no producer activity: an idle live subscription should emit only on the
  keepalive, the force-flush tick should stay silent with no pending window,
  and a terminal resource should stop every timer. Today all three fire
  unconditionally.
- A `dd` command at the default 10 MiB cap burns a core in the producer
  because each 8 KiB publish copies the whole buffer.
- A single `resources/read` can emit 10 MiB and then, after a wrap, emit
  nothing at all.
- Lanes, tasks, peers and map entries accumulate until the 16-per-URI and
  1,024-global caps refuse new work (`config/internal/mod.rs:200`, `:205`).
- The lifetime knobs the tool description advertises
  (`tool_router.rs:2388`) have no effect.

## Decision provenance

The orchestrator split the measured problem into the five areas under the
owner's instruction to proceed; the split and this boundary are registered for
the owner's review. The mechanisms (where the end link lives, how the reaper
runs, the buffer chunk type, the coalescing carrier) are plan decisions and are
listed as open questions in `research.md` §10. ADR 0009 records the context,
the drivers, the options and the constraints.

## Behavior after the feature

1. An idle live subscription produces exactly one notification per keepalive
   interval and nothing on the force-flush tick; a terminal resource produces
   no timer notification after its final window. A pending window, including a
   zero-byte `poke`, produces exactly one notification, whichever branch wakes
   first.
2. A threshold crossing flushes promptly but no more than once per cooldown;
   the default cooldown is 10 ms. The dirty flag, not the byte count alone,
   decides delivery.
3. Every terminal path delivers at most one final notification for the pending
   bytes, closes every lane bound to the resource, drops every peer
   subscription on it, removes every per-resource map entry and stops the
   debouncer. After the terminal call, no notification for that URI is
   produced by a timer.
4. `ssh_disconnect` and `ssh_disconnect_agent` close the health lane of every
   session they tear down.
5. `auto_close` and `lease` lanes close without `sub_close`; a later
   `sub_close` answers `SUB_NOT_FOUND`.
6. Peer GC closes the lanes of closed peers and calls the hexagonal
   `gc_closed_peers`.
7. One `resources/read` returns at most the configured cap and advances the
   cursor by the returned bytes, so `?cursor=auto` paginates the backlog
   without skipping and without freezing.
8. Ring truncation compensates both the legacy and the hexagonal cursors, and
   the serial cursor cache.
9. A write with no inline lane performs no heap allocation on the subscription
   hot path. Inline bursts are coalesced inside a bounded window while `seq`
   and `cursor_after` stay strictly monotonic.
10. A producer publish copies only the new bytes; a snapshot shares the
    existing chunks.
11. No tool, argument, response key, status value, mime type, notification
    method or error code changes; the three new environment variables are
    documented and default to the fixed behavior.

## Invariants

- **I-1** While at least one consumer of a URI exists, exactly one debouncer
  task exists for it; when the last consumer goes, the task goes (008 FR-004
  stays in force).
- **I-2** One pending byte window produces at most one notification.
- **I-3** No terminal path leaves a lane, a peer subscription, a task or a
  per-resource map entry behind.
- **I-4** A read cursor never exceeds `buffer_size` and never advances past a
  byte the response did not return.
- **I-5** `seq` and `cursor_after` strictly increase across fragments of one
  lane; the concatenated fragment bytes equal the produced bytes.
- **I-6** No hot-path state type carries a `Mutex` or an `RwLock` (P-02).
- **I-7** A snapshot is a complete prefix of the produced stream and its
  length never exceeds the cap.
- **I-8** The wire shape and the error taxonomy are unchanged; only three
  environment variables are added (`SSH_NOTIFY_FLUSH_NOW_MIN_MS`,
  `SSH_RESOURCE_READ_MAX_BYTES`, `SSH_INLINE_PUSH_COALESCE_MS`).

## User Stories

- As a Claude Code host, I want an idle subscription to stop burning CPU, so
  that a session can stay open without a core at 100%.
- As an operator, I want one notification per pending window, so that the
  host is not woken twice for the same bytes.
- As a host, I want a lane to close when its shell, command, transfer, serial
  port, rsync session or SSH session ends, so that open/end cycles do not
  exhaust the caps.
- As a host, I want `auto_close` and `lease` to do what their names say, so
  that a forgotten `sub_close` does not leak a lane.
- As a host, I want one `resources/read` to return a bounded window, so that
  a 10 MiB buffer does not arrive as one JSON-RPC line.
- As a host, I want `?cursor=auto` to page through a wrapped ring instead of
  stalling at zero bytes.
- As an operator, I want the producer to copy only new bytes, so that a `dd`
  does not melt the CPU and the RSS stays bounded.

## Out of Scope

- No new tool, argument, response field, status value, mime type or error
  code. The three environment variables are the only additions:
  `SSH_NOTIFY_FLUSH_NOW_MIN_MS`, `SSH_RESOURCE_READ_MAX_BYTES` and
  `SSH_INLINE_PUSH_COALESCE_MS`.
- No change to the authentication, authorization or transport-encryption
  surface.
- No change to the lane `LagPolicy` semantics or to the filter pipeline.
- No change to the lifecycle refcount, the cascade coordinator or the
  auto-disconnect hook.
- No repair of the `sub_open` guard/open window (`session.md:380-385`), of the
  `sub_close` documentation drift (`session.md:375-379`), of the daemon
  `subscribe`/`unsubscribe` op mapping (`session.md:386-397`) or of the
  `scripts/chaos_v5_subscribe.py` retired prefixes (`session.md:419-427`).
- No change to the per-session composition model; the mux work only drains
  what exists.
- No release build, install or signing (P-07).

## Functional Requirements

### FR-001 The `waker` arm broadcasts only when the resource is dirty

The per-resource debouncer state carries a `dirty: AtomicBool` next to the
byte counter. `poke()` stores `true` (Release) before it notifies the waker;
`record_bytes()` stores `true` before it does anything else, including before
the `SSH_NOTIFY_FLUSH_BYTES = 0` early return. A single helper swaps the flag
with `swap(false, AcqRel)`, swaps the counter, and reports whether either the
flag was set or the counter was non-zero; `broadcast_and_reset` calls it and
broadcasts only when it reports pending work.

After the debounce sleep, the `waker` arm takes that snapshot. A genuine
`poke` with zero bytes and no `record_bytes` still delivers one notification
(the flag was set). A stale permit left by a `poke` that another arm already
served sees `dirty == false && bytes == 0` and stays silent.

**Acceptance.**
`crate::adapters::subscription::memory_registry::tests::pacing::waker_flush_with_no_pending_bytes_is_silent_sync`
subscribes a peer, sends one `poke` and then immediately records a
threshold-sized window so the biased `flush_now` arm broadcasts first and
clears the flag; the stored `waker` permit wakes after the debounce, sees
`dirty == false && bytes == 0` and must stay silent. The test asserts exactly
one notification in 1.5 s, not zero.
`...::zero_byte_poke_delivers_once_sync` sends one `poke` while no other arm can
run and asserts exactly one notification.
`...::stale_poke_permit_after_a_broadcast_is_silent_sync` stores a `waker` permit,
lets a keepalive (50 ms) broadcast and clear the flag, waits past the debounce
and asserts the later `waker` wakeup delivers nothing.
`...::threshold_crossing_during_debounce_yields_one_notification_sync` records one
threshold-sized window, immediately records a `poke`, and asserts exactly one
notification for the URI after 1.5 s.
`...::zero_threshold_still_delivers_pending_bytes_sync` sets
`SSH_NOTIFY_FLUSH_BYTES = 0`, records bytes, pokes and asserts one delivery
whose `bytes_added` is the recorded count. The legacy twin lives in
`crate::adapters::subscription::legacy::tests` with the same names. All are
sync `#[test]` wrappers and bound every wait.

### FR-002 The force-flush tick broadcasts only when the resource is dirty

The force-flush arm takes the same snapshot as FR-001. A resource with no new
bytes produces no force-flush notification; a resource with pending bytes that
has been silent longer than the force-flush interval produces one.

**Acceptance.**
`...::force_flush_with_no_pending_bytes_is_silent_sync` runs the task with a 50 ms
force-flush interval, waits 300 ms and asserts zero notifications.
`...::force_flush_delivers_pending_bytes_sync` records bytes without a threshold
crossing, waits one interval and asserts exactly one notification carrying the
pending count through the lane `bytes_sent` path.
`...::force_flush_delivers_a_zero_threshold_write_sync` repeats the check with
`SSH_NOTIFY_FLUSH_BYTES = 0`. Both registries, all sync `#[test]` wrappers.

### FR-003 The keepalive is the only idle broadcast

The keepalive arm stays unconditional and fires once per
`SSH_NOTIFY_KEEPALIVE_S`; it takes the same snapshot, clears the flag and
counter, and broadcasts even when the snapshot reports no pending work. Its
notification is distinguishable from a force-flush notification only by
cadence; the wire shape is unchanged.

**Acceptance.**
`...::keepalive_fires_on_an_idle_resource_sync` runs the task with a 50 ms
keepalive, no writes, and asserts one notification per interval within a
bounded wait, and that the force-flush counter does not move.
`...::keepalive_clears_a_pending_window_sync` records bytes, waits for the
keepalive, and asserts the following debounce wakeup is silent.
`scripts/test_v47_subscriptions.py::test_s15_keepalive_fires_after_idle`
stays green with its 5 s clamped interval.

### FR-004 A threshold crossing is rate-limited by a cooldown

The `flush_now` arm takes the FR-001 snapshot, broadcasts immediately when
the last broadcast is at least `SSH_NOTIFY_FLUSH_NOW_MIN_MS` old and otherwise
sleeps the remainder before broadcasting. Bytes recorded during the cooldown
are included in the next window. The cooldown is resolved once at task start
from `SSH_NOTIFY_FLUSH_NOW_MIN_MS` (default `10`, clamp `[0, 1_000]`, `0`
disables). A `flush_now` wakeup whose snapshot reports no pending work is
silent. `record_bytes()` notifies `flush_now` only when the threshold is
non-zero and crossed; with `SSH_NOTIFY_FLUSH_BYTES = 0` the window is still
delivered by the `waker` or force-flush arm because the dirty flag was set.
`byte_triggered_flushes` increments once per broadcast actually performed, not
once per notification permit.

**Acceptance.**
`...::flush_now_is_rate_limited_to_the_cooldown_sync` records 100 threshold-sized
windows in a tight loop with a 10 ms cooldown and asserts the delivered count
is at most 25 and at least 2.
`...::bytes_recorded_during_cooldown_are_delivered_at_the_end_sync` records one
window, then a second inside the cooldown, and asserts the second broadcast
carries both windows.
`...::flush_now_with_a_stale_permit_is_silent_sync` leaves a permit after a
broadcast and asserts no second notification. All sync `#[test]` wrappers, both
registries.

### FR-005 Every terminal path flushes, closes, drops and stops

One resource-end operation runs on every terminal path and performs, in order:
one final broadcast when the dirty flag is set or the window is non-zero,
close of every lane bound to the URI, drop of every peer subscription on the
URI, stop of the debouncer regardless of the remaining consumer count, and
removal of every per-resource map entry (FR-019). The paths are:

- command completed, failed, cancelled and timed out
  (`client.rs:757-817`; the status watcher at `russh_adapter.rs:577-640`);
- shell close (`russh_adapter.rs:784-818`) and remote EOF or channel close
  (`:1498-1527`, `:1566`);
- transfer completed, failed and cancelled (`sftp.rs:780-854`);
- serial close (`serial/state.rs:399-406`) and serial reader EOF or error
  (`:573-595`, `:625-629`);
- rsync `SyncCompleted` and `SessionFailed` (`rsync_sync.rs:795-813`);
- session disconnect (`disconnect_session.rs:202-222`), agent disconnect
  (`disconnect_agent.rs:200-221`), and the per-session forward teardown
  (`russh_adapter.rs:437-450`, `:695`).

The final notification is delivered before the lane close; the close is
best-effort and idempotent.

**Acceptance.** One sync `#[test]` wrapper per path family:
`...::shell_close_delivers_the_pending_bytes_then_closes_the_lane_sync`,
`...::remote_shell_eof_closes_the_lane_and_marks_the_shell_closed_sync`,
`...::command_completion_delivers_the_pending_bytes_then_closes_the_lane_sync`,
`...::command_cancel_delivers_the_pending_bytes_then_closes_the_lane_sync`,
`...::transfer_terminal_delivers_then_closes_the_lane_sync`,
`...::serial_close_delivers_then_closes_the_lane_sync`,
`...::serial_reader_eof_delivers_then_closes_the_lane_sync`,
`...::rsync_terminal_delivers_then_closes_the_lane`,
`...::forward_close_delivers_then_closes_the_lane_sync`. Each observes one
notification for the pending bytes, zero lanes for the URI, no debouncer and
no map entry. The command and shell proofs live in
`crate::application::subscription_admin::tests`; the transfer, serial, rsync
and forward proofs live in their adapter test modules. The six patch tests
`closing_the_shell_leaves_its_lane_open`,
`completed_command_leaves_its_lane_open`,
`command_completion_does_not_flush_pending_bytes_before_the_terminal_write`,
`shell_close_does_not_flush_pending_bytes_before_the_terminal_write`,
`open_and_end_cycles_leak_one_lane_each_until_the_cap_refuses` and
`open_and_end_cycles_exhaust_the_global_cap` are adapted in place and become
the cycle and ordering proofs (`/var/tmp/ssh-mcp/end-repro.patch`).

### FR-006 Session and agent disconnect close the health lane

`DisconnectSessionUseCase` and `DisconnectAgentUseCase` close
`session://<id>/health` through the same resource-end operation as every other
resource of the session. The health lane is no longer the survivor.

**Acceptance.**
`crate::application::disconnect_session::tests::session_disconnect_closes_the_health_lane_too_sync`
and
`crate::application::disconnect_agent::tests::agent_disconnect_closes_the_health_lane_too_sync`
open a shell, a command, a transfer and a health lane, run the disconnect and
assert zero lanes, zero debouncers and zero per-resource entries. The two
existing tests are adapted and renamed.

### FR-007 A remote shell EOF marks the shell closed

When the reader loop ends on `Eof`, `Close` or `None`, the shell transitions
to `Closed` in the repository through the existing shell status sink, its
lanes close and its resource state is removed. The local tail is flushed first
(`russh_adapter.rs:1511-1526`).

**Acceptance.**
`crate::adapters::ssh::russh_adapter::tests::remote_shell_eof_marks_the_shell_closed`
drives a reader with a synthetic `Eof` and asserts the sink received
`mark_closed`, the tail is in the history and the lane is gone. It is a
sync `#[test]` wrapper.

### FR-008 Serial close and reader EOF publish a final event, then close

`serial_close` and the reader exit path emit one final sequence and `poke` for
`serial://<id>/output` before the port is removed from the registry, then run
the resource-end operation. A read after the close may answer
`INVALID_ARGUMENT` because the port is gone; that is unchanged.

**Acceptance.**
`crate::adapters::serial::state::tests::serial_close_publishes_a_final_event_then_closes`
and `...::serial_reader_eof_publishes_a_final_event_then_closes` register a
recording forwarder, close the port through each path, and assert one final
poke, one resource-end call, zero serial cursors and an empty registry entry.
Both sync `#[test]` wrappers.

### FR-009 Rsync terminal states publish and close

`RsyncProgressEvent::SyncCompleted` and `SessionFailed` emit one terminal
sequence and `poke` for `rsync://<id>/progress` and run the resource-end
operation. The session status flip stays.

**Acceptance.**
`crate::application::rsync_sync::tests::sync_completed_publishes_then_closes_sync`
and `...::session_failed_publishes_then_closes_sync` drive `apply_terminal_event`
with a recording forwarder and assert one terminal event, one end call and no
lane. Both sync `#[test]` wrappers.

### FR-010 `auto_close` and `lease` are enforced

A lane opened with `SubscriptionLifetime::AutoClose { grace_ms }` closes after
`grace_ms` of consumer inactivity. A lane opened with
`SubscriptionLifetime::Lease { ttl_secs }` closes after `ttl_secs` from the
open, regardless of activity. `Manual` never auto-closes. Activity is a
successful notification delivery to the lane and a successful cursor advance
by a read on the lane URI; `sub_stats` and `sub_list` are observation only.
`grace_ms = 0` and `ttl_secs = 0` close on the first reaper tick after the
open. Expiry uses the same close path as `sub_close`, so the close sink and
the resource-end operation run. A close after expiry answers `SUB_NOT_FOUND`.

**Acceptance.**
`crate::application::subscription_admin::subscribe::tests::auto_close_lane_is_reaped_after_grace_window_sync`
(adapted from `/var/tmp/ssh-mcp/sub-repro.patch`),
`...::lease_lane_outlives_its_ttl_sync` (adapted, now asserting the close),
`...::auto_close_activity_extends_the_grace_window_sync`,
`...::auto_close_zero_grace_closes_on_the_first_tick_sync`,
`...::lease_zero_ttl_closes_on_the_first_tick_sync`,
`...::manual_lane_is_never_reaped_sync` and
`...::close_after_expiry_returns_sub_not_found_sync`. Each is a sync `#[test]` wrapper
with a bounded wait of at most 2 s and a grace or TTL of 50-100 ms.

### FR-011 Peer GC closes closed-peer lanes and calls the hexagonal registry

`run_peer_gc_tick` calls a forwarder operation that (a) invokes
`MemoryRegistry::gc_closed_peers`, (b) closes every lane whose stored peer
`is_closed()` and (c) runs the resource-end operation for each URI left
empty. The legacy registry and `PeerTable` pruning stay.

**Acceptance.**
`crate::adapters::subscription::legacy::tests::gc::gc_closes_lanes_of_closed_peers_sync`
registers a closed peer lane and a live peer lane, runs one tick, and asserts
only the closed lane is gone and its state removed.
`...::gc_calls_the_hexagonal_registry_sync` uses a recording forwarder and asserts
the call. Both sync `#[test]` wrappers.

### FR-012 Terminal cleanup is idempotent and race-safe

Two terminal calls for one URI, a terminal racing a `sub_open`, and a terminal
racing a lane close all converge: at most one final notification, zero
surviving lanes of the old resource, no orphaned debouncer, no entry
recreated after the cleanup except by a genuinely new consumer. Cleanup takes
the `debounce_tasks` entry under the same shard guard as `ensure_debouncer`
and `release_if_idle_uri`.

**Acceptance.**
`...::double_terminal_is_a_noop_sync`, `...::terminal_racing_open_leaves_one_live_consumer_sync`
(200 rounds), `...::terminal_racing_close_is_idempotent_sync` (200 rounds). Each
round asserts the consumer count, the task count and the map counts.

### FR-013 The end link respects P-01 and forms no cycle

The resource-end operation is reached through a port (the existing
`ProducerForwarder` or a new port) installed by composition; no adapter
imports `crate::application`. Every handle the link captures is weak or
short-lived. The release test
`crate::adapters::subscription::lane_bridge::tests::adapter_and_bridge_are_released_after_drop_sync`
stays green, and the registry is released after the last consumer leaves.

**Acceptance.**
`...::terminal_cleanup_holds_no_strong_cycle_sync` opens a lane, runs a terminal,
drops every external handle and awaits `Weak::upgrade() == None` within 2 s.
`adapter_and_bridge_are_released_after_drop_sync` stays green. A text check over
the diff shows no `crate::application` import under `src/adapters/`.

### FR-014 `resources/read` is bounded per call

Every `resources/read` on `shell://`, `command://`, `serial://` and
`forward://` returns at most `SSH_RESOURCE_READ_MAX_BYTES` bytes of payload.
The cap is resolved once per process from `SSH_RESOURCE_READ_MAX_BYTES`
(default `65_536`, clamp `[1_024, 1_048_576]`, `0` disables). The cap applies
to shell text, command stdout plus stderr combined, serial text and forward
events. Snapshot kinds (transfer, session, rsync) are unchanged.

The cap replaces the hardcoded `COMMAND_BLOCK_CAP_BYTES` tail truncation in
`render_command_body` (`resource_handlers.rs:393`, `:742-758`). The command
window is split between stdout and stderr so the returned total never exceeds
the cap: stdout first, then stderr with the remaining budget. The renderer
receives the same resolved cap and truncates only when a single stream is
larger than the window it was given; with a cap above 64 KiB or with `0`
(disabled) it must not drop a byte the cursor already advanced over. The
constant stays as the default value of the resolver so the default render is
byte-identical to today. A cap of `0` renders the whole window and a window
larger than the old 64 KiB is fully delivered.

**Acceptance.**
`crate::application::read_resource::tests::read_shell_is_capped_per_call_sync`,
`...::read_command_is_capped_per_call_sync`,
`crate::infra::mcp::resource_handlers::tests::read_serial_is_capped_per_call`
and `...::read_forward_is_capped_per_call_sync` seed more than the cap and assert
`payload.len() <= cap`, `buffer_size` unchanged and `cursor == start + len`.
`...::command_render_does_not_drop_bytes_counted_into_the_cursor` uses a
128 KiB cap and 100 KiB of stdout, asserts the rendered text contains all
100 KiB and the cursor equals 100 KiB, then repeats with cap `0`.
`crate::infra::mcp::resource_handlers::tests::command_render_honours_the_resolved_cap`
calls `render_command_body` with 8 KiB of each stream and a 4 KiB cap and
asserts the rendered payload is at most the cap. The unit tests drive the cap
through a `#[cfg(test)]` constructor; the process-wide resolver is tested in
`crate::adapters::config::internal::tests` with the clamp and the `0` disable.

### FR-015 `?cursor=auto` paginates without skipping or freezing

The cursor advances only by the bytes returned. Successive `?cursor=auto`
reads walk the backlog one window per call and end at the tail; a read at the
tail returns empty and leaves the cursor unchanged. An explicit `?cursor=N`
behaves the same from `N`. When the cap cuts a UTF-8 sequence on a text
scheme, the cut backs off to the code-point boundary and the complete
code point is delivered by the next window. On `command://` the renderer
receives the same window the cursor counted, so no rendered byte is lost at
any cap value and the next `auto` read starts exactly after the delivered
window. `buffer_size`, `last_seq`, `status`, `kind` and the mime type are
unchanged.

**Acceptance.**
`...::auto_cursor_paginates_without_skip_or_freeze_sync` writes three times the cap,
reads with `auto` until empty, concatenates and compares byte-for-byte with
the produced stream, asserting a non-decreasing cursor and an unchanged
`buffer_size`. `...::cap_boundary_is_utf8_safe_sync` places a four-byte code point
across the boundary and asserts the reconstructed stream is valid UTF-8 and
complete. Both sync `#[test]` wrappers.

### FR-016 Truncation compensation reaches every cursor index

`SubscriptionRegistry::compensate_truncation` forwards the dropped count to
the installed `ProducerForwarder`, whose `MemoryRegistry` implementation
decrements `peer_progress` and `sub_progress`. The serial flush decrements
`SERIAL_PEER_CURSORS` by the dropped count with a saturating floor. All
decrements saturate at zero.

**Acceptance.**
`...::compensate_truncation_reaches_the_hexagonal_cursor_sync` installs a
`MemoryRegistry` forwarder, sets a cursor, calls the legacy compensation and
asserts the hexagonal cursor moved.
`...::auto_cursor_survives_a_ring_wrap` produces past the ring cap and asserts
a subsequent auto read returns fresh bytes instead of zero.
`crate::adapters::serial::state::tests::serial_cursor_is_compensated_on_truncation`
drives the serial flush past its cap and asserts the cursor saturates at zero.
All sync `#[test]` wrappers.

### FR-017 The no-inline fast path allocates nothing

With no lane on the URI opted into inline push, `record_bytes_with_tail`
performs no heap allocation for subscription bookkeeping: no `format_uri`, no
lane `Vec`, and no key `String` on a warm resource. `next_seq` and `poke` are
allocation-free on a warm resource too. The opt-in counter is a lock-free
`AtomicUsize` on the lane adapter, incremented on the false→true transition,
decremented on a true→false flip and on lane removal, and exposed through the
bridge.

**Acceptance.**
`tests/allocation_free_fast_path.rs` installs a counting global allocator,
warms one resource, and asserts zero allocations across
`record_bytes_with_tail`, `next_seq` and `poke`.
`crate::adapters::subscription::subscriber_lane::tests::inline_lane_counter_tracks_opt_in_and_close`
asserts 0 → 1 → 0 across `set_inline_push(true)`, `set_inline_push(false)` and
close, and 0 after a close of an opted-in lane.

### FR-018 Inline bursts are coalesced inside a bounded window

The synchronous inline path accumulates byte windows for a URI and ships them
coalesced. The coalescing window is `SSH_INLINE_PUSH_COALESCE_MS` (default
`10`, clamp `[0, 1_000]`, `0` ships per write). A flush happens when the
window elapses or when the accumulated bytes reach
`SSH_INLINE_PUSH_MAX_BYTES_PER_NOTIFY`; the accumulated bytes are additionally
bounded to a multiple of that cap. `seq` is allocated at flush time, one slot
per fragment, and `cursor_after` is computed after the concatenation, so both
stay strictly monotonic and gap-free. UTF-8 back-walk and
`truncated` marking are unchanged. A paused lane is skipped at ship time. The
async `notify_lanes_inline_bytes` path stays immediate. The legacy
`notify_lanes` entry passes the real byte count to `ship_legacy_notify`
instead of the empty slice it passes today (`lane_bridge.rs:505-522`), so the
lane `bytes_sent` counter moves for a delivered window.

**Acceptance.**
`...::inline_burst_is_coalesced_sync` enqueues 1,000 windows inside one window and
asserts fewer than 1,000 notifications while the concatenated bytes equal the
produced bytes. `...::coalesced_fragments_keep_seq_and_cursor_monotonic_sync`
asserts strictly increasing `seq` and `cursor_after` and a final
`cursor_after` equal to the produced byte count.
`...::inline_coalesce_zero_ships_per_write_sync` asserts one notification per
write with the knob at `0`.
`...::legacy_notify_records_the_delivered_byte_count_sync` asserts the lane
`bytes_sent` grows by the delivered window. All sync `#[test]` wrappers.

### FR-019 Resource end removes every per-resource entry

The resource-end operation removes the URI's entries from `debounce_tasks`,
`wakers`, `flush_now`, `bytes_since_flush` (the dirty flag and counter pair),
`sequence_counters`, `event_tails`, `peer_progress`, `sub_progress`, the
legacy `sequence_counters` and the inline channel map. `sub_close` also
removes the closed lane's `sub_progress` entry and removes `peer_progress`
only when the peer has no other lane and no peer subscription on the URI. A
read of a still-present terminal row after cleanup starts at cursor `0` and
reports `last_seq = 0`.

Consumer stop and resource end are distinct. `release_if_idle_uri` (reached by
`sub_close` and by `resources/unsubscribe`) removes only the debouncer state,
including `bytes_since_flush`, and keeps `sequence_counters` and `event_tails`
because the resource may still be read. `resource_end` (a terminal resource)
removes every map. Feature 008's
`per_resource_maps_keep_the_sequence_and_tail_after_a_stop_sync` therefore stays
unchanged and green; its `bytes_since_flush` assertion keeps working because
the field keeps its name and map shape and only its value type grows the dirty
flag.

**Acceptance.**
`...::resource_end_removes_every_per_resource_map_sync` runs eight open/end cycles
and asserts every map is empty. `...::consumer_stop_keeps_the_sequence_and_tail`
closes a lane without a terminal resource and asserts `sequence_counters` and
`event_tails` keep their entries (the 008 test, unchanged).
`...::sub_close_removes_the_peer_cursor_sync` reads one URI with `auto`, closes the
lane and asserts the peer cursor entry is gone.
`...::post_terminal_read_restarts_at_zero_sync` asserts the first read after a
command completion returns the full buffer with cursor equal to the returned
length. All sync `#[test]` wrappers.

### FR-020 `sub_replay` reaches a consumer

The production composition drains the lane mpsc: either the mux drain is
spawned and its outbound receiver is kept for the composition lifetime, or
`sub_replay` delivers without the queue. After a replay the marker is
consumed, the queue does not fill across repeated replays, and no
composition-lifetime task outlives the composition. `lagged_recoveries` moves
once per replay.

**Acceptance.**
`...::replay_reaches_the_consumer_sync` replays `SSH_LANE_BUFFER + 1` times and
asserts the receiver drained every marker and `lagged_recoveries` equals the
attempts. `...::no_composition_task_outlives_the_composition_sync` drops the
composition after a replay and asserts the task count returns to zero within
2 s. Both sync `#[test]` wrappers.

### FR-021 Producer buffers append and evict without full copies

`RunningShell::history` and `RunningCommand::output_history` publish an
immutable snapshot over a chunk list. A publish copies only the new bytes and
an `Arc` of the chunk list; eviction drops whole oldest chunks; a snapshot
shares the chunks. `produced_total` stays monotonic and is incremented before
eviction. The runtime `max_buffer_size` is still honoured per append. No
`Mutex` or `RwLock` enters either state type.

**Acceptance.**
`...::chunked_append_copies_only_the_new_chunk_sync` publishes 10 MiB in 8 KiB
chunks and asserts the copied-byte counter stays within a small multiple of
the new bytes. `...::chunked_eviction_keeps_the_cap_sync` and
`...::snapshot_shares_chunks_sync` assert the cap and `Arc` identity. The serial
flush has the equivalent `...::serial_flush_shares_chunks_sync`. All sync `#[test]` wrappers.

### FR-022 Buffer semantics and loom invariants are preserved

Head truncation keeps the newest bytes, the cap `0` means unbounded, a chunk
larger than the cap keeps its tail, `shell_produced_total` keeps its cumulative
meaning, and the per-call `max_buffer_size` override is applied. A loom model
under `tests/lockfree_invariants.rs` runs one writer append/evict against one
reader snapshot and asserts a fully formed, prefix-consistent snapshot whose
length never exceeds the cap.

**Acceptance.**
The adapted property and unit tests named in `research.md` §8 keep their
assertions. `tests/lockfree_invariants.rs::loom_chunk_append_evict_snapshot_is_consistent`
is `#[cfg(loom)]` and passes under `RUSTFLAGS="--cfg loom"`.

### FR-023 No wire change and the code rules hold

No tool, argument, descriptor, answer key, status value, mime type,
notification method or error code changes. `make tools-export-check` exits 0
with `unchanged` twice. Production code stays panic-free (P-03), uses full
`crate::` imports, has no new `#[allow]`/`#[expect]`, and no added comment
names a feature, an FR id or a work item.

**Acceptance.**
`make tools-export-check` and
`git diff --stat docs/TOOL_CATALOG.md docs/tool-catalog.json` are clean. Four
decidable checks: no added line contains `unwrap`, `expect(`, `panic!`,
`#[allow` or `#[expect]`; `grep -rn 'super::' src` does not grow; no added
comment contains `FR-` or `009`; the `fqcn.relative-super` and `branch.else`
counts do not grow.

### FR-024 The gate is green and the corpus is current

The P-06 gate (`doc/arch/memory/constitution.md:109-112`) passes in the dev
profile, and `session.md`, `doc/arch/functional/functional.md` and
`doc/arch/observability/observability.md` record the repaired defects and the
new invariants. `speckit validate` reports zero errors and zero warnings on
the feature's artifacts.

**Acceptance.**
`cargo fmt --all -- --check`, `cargo check --all-features --all-targets`,
`cargo clippy --all-features -- -D warnings`, `cargo build --bins`,
`cargo nextest run --test-threads num-cpus --lib`,
`cargo nextest run --test-threads num-cpus --tests --features test-fixtures`,
`cargo build --no-default-features --target-dir target/no-default-features`,
the Python suites of the feature-008 list, and `make tools-export-check` all
exit 0. `cargo audit` exits 1 on the pre-existing `RUSTSEC-2026-0543`
("chrono is unmaintained", no fixed upgrade, measured on 2026-11-30) and adds
no new advisory. `speckit validate` exits 0 with zero errors and zero
warnings. No test is removed, ignored or renamed except the two cascade tests
and the two sync inline tests named in `research.md` §8. The seven Python
files exist at `scripts/test_http.py`, `scripts/test_transfer_progress.py`,
`scripts/test_v7_rsync_http.py`, `scripts/test_v47_subscriptions.py`,
`scripts/test_v47_idempotency.py`, `scripts/test_v5_adversarial.py` and
`scripts/test_v51_flush_bytes.py`.

## Non-Functional Requirements

### NFR-001 Command producer CPU

On the 5 s `dd` probe at the default 10 MiB command cap, the process stays
below 30% of one core over the run. Baseline: 98%-107%.

### NFR-002 Shell producer CPU and RSS

On a 60 s stream of 80-byte lines at 40 KB/s, the process stays below 10% of
one core and grows less than 10 MiB of RSS. Baseline: 36.3% and +70 MB over
the shorter probe.

### NFR-003 Inline notification rate

On the 5 s `dd` probe with `inline_push=true`, the process emits at most 500
`notifications/ssh/output` per second and every produced byte reaches the
peer. Baseline: 2,006 per second.

### NFR-004 Idle notification rate

A subscribed resource with no writes emits one notification per 30 s
keepalive (two in a 60 s window, allowing the boundary tick) and none from
the force-flush tick. Baseline: twelve empty force flushes plus two
keepalives.

### NFR-005 Read latency

A capped read on a local 10 MiB shell buffer returns within 100 ms on the
session host. The cap bounds the JSON-RPC line to the configured bytes plus
the `_meta` envelope.

### NFR-006 Hot-path allocation

`record_bytes_with_tail`, `next_seq` and `poke` allocate zero bytes on a warm
resource with no inline lane (FR-017).

### NFR-007 Lock freedom

No `Mutex` or `RwLock` field enters `MemoryRegistry`, `SubscriberLaneAdapter`,
`LaneFanoutBridge`, `RunningShell`, `RunningCommand`, `OutputBuffer` or
`RingBuffer`. P-02 holds.

### NFR-008 Bounded subscription state

After eight open/end cycles on distinct ids, every per-resource map has zero
entries and zero tasks exist. No per-resource state survives a terminal path.

### NFR-009 Bounded task count

No task outlives its composition; the reaper and the mux drain, when present,
exit on drop or on a cancelled token.

### NFR-010 Dev profile

Every command runs in the dev profile with `RUSTC_WRAPPER=sccache` and the
exported `CARGO_BUILD_JOBS`; nextest is the only test runner. No release
build, install or signing.

### NFR-011 Language and signatures

Every artifact and code comment is en-US. No attribution line is added.

## Edge Cases

- A `poke` or threshold crossing with no task: the dirty flag and bytes
  accumulate; the next consumer's ensure delivers one window (008 FR-014
  stays green).
- A genuine zero-byte `poke`: one notification, because `poke` sets the dirty
  flag.
- A stale permit left after another arm already cleared the flag and the
  counter: silent.
- `SSH_NOTIFY_FLUSH_BYTES=0`: `record_bytes` still sets the dirty flag and
  counts the bytes; the threshold notify and the cooldown are skipped and the
  `waker` or force-flush arm delivers the window.
- `SSH_NOTIFY_FLUSH_NOW_MIN_MS=0`: every crossing flushes, as today.
- The keepalive takes the snapshot and clears the dirty flag, so the following
  debounce wakeup is silent.
- `SSH_RESOURCE_READ_MAX_BYTES=0`: reads return the whole window, as today.
- A read at the tail: empty payload, cursor unchanged.
- A cap that splits a UTF-8 code point: the cut backs off; the next read
  delivers the code point.
- A ring wrap between two auto reads: the cursor is compensated and the read
  continues.
- A terminal call with no task and no lane: no-op.
- A double terminal: one notification at most, no panic.
- A terminal racing a new `sub_open`: the new consumer keeps one task.
- A `sub_close` after an auto-close or lease expiry: `SUB_NOT_FOUND`.
- `grace_ms = 0` and `ttl_secs = 0`: close on the first tick.
- A paused lane at a terminal: the final notification is skipped, the lane
  still closes.
- A closed peer with several lanes: every lane closes and every URI ends.
- A serial device unplugged mid-read: the reader error path ends the resource.
- An inline burst larger than the dispatch channel: the newest windows are
  dropped with the existing debug line and the debouncer path still covers
  the bytes.
- A command with no reader because the channel open failed: the failure path
  ends the resource.
- A buffer cap smaller than one chunk: the chunk tail is kept.
- A snapshot concurrent with eviction: the snapshot is a complete prefix.
- A `forward://` tail at its 64 KiB cap: the read cap still bounds the
  response.

## Security Requirements

- **Data sensitivity/classification.** No payload changes. The feature reads
  the same resource bytes and the same per-URI tables; the read cap reduces
  the amount of one response. No secret is read.
- **Authentication/authorization.** No authenticated surface is added. The
  end operation is in-process and grants no access a `sub_close` or a
  `resources/unsubscribe` would not grant.
- **Input validation.** The URI is already parsed before a lane exists
  (`read_resource.rs:156-192`); the three new environment values are parsed
  with the existing `u64`/`usize` + clamp pattern and fall back to the default
  on a parse error. A malformed URI stays a no-op on the end path and an
  `INVALID_ARGUMENT` on the read path.
- **Cryptography in transit/at rest.** None is added; no key or certificate
  is touched.
- **Logging/audit.** No new log line on the hot path. The existing debug
  lines for a full inline channel and a failed notify stay. A missed cleanup
  is visible as a non-zero map length through `sub_stats_all`; a closed
  resource is visible as the absence of notifications.
- **Error-handling information exposure.** The read errors keep their
  `map_resource_error` mapping; the end operation is infallible and swallows
  only best-effort transport errors, as `close_lanes_for_resource` does today
  (`disconnect_session.rs:185-187`).

## Acceptance Scenarios

Given a subscribed resource with no pending bytes
When  the force-flush and keepalive ticks elapse
Then  only the keepalive notifies (FR-001, FR-002, FR-003).

Given one pending byte window
When  a threshold crossing and a poke race
Then  exactly one notification is delivered (FR-001, FR-004).

Given a zero-byte poke, or a write with `SSH_NOTIFY_FLUSH_BYTES=0`
When  the debouncer wakes
Then  the window is delivered once (FR-001, FR-002).

Given a stale permit left after another arm already broadcast
When  the debouncer wakes again
Then  no second notification is delivered (FR-001, FR-004).

Given a shell, command, transfer, serial port, rsync session or forward
When  it reaches a terminal state
Then  the pending bytes are delivered once, the lanes close and the state is
      removed (FR-005, FR-007, FR-008, FR-009).

Given a session with a `session://<id>/health` lane
When  the session or its agent disconnects
Then  the health lane closes with the others (FR-006).

Given an `auto_close` or `lease` lane
When  its grace or TTL elapses
Then  the lane closes without `sub_close` (FR-010).

Given a closed peer with open lanes
When  the peer GC ticks
Then  its lanes close and the hexagonal registry is pruned (FR-011).

Given a resource with more than the read cap buffered
When  `resources/read?cursor=auto` repeats
Then  each call returns at most the cap, the cursor advances by the returned
      bytes and the stream is reconstructed without a skip or a freeze
      (FR-014, FR-015).

Given a ring that wrapped under a slow reader
When  the reader polls with `?cursor=auto`
Then  the compensated cursor returns fresh bytes (FR-016).

Given no inline lane
When  a producer writes
Then  the subscription hot path allocates nothing (FR-017).

Given an inline burst
When  the coalescing window elapses
Then  the fragments are shipped in order with monotonic `seq` and
      `cursor_after` (FR-018).

Given eight open/end cycles
When  the last terminal returns
Then  every per-resource map is empty (FR-019).

Given a producer at the 10 MiB cap
When  it publishes 8 KiB chunks
Then  only the new chunk is copied and the snapshot shares the old ones
      (FR-021, NFR-001, NFR-002).

Given the repaired tree
When  `make tools-export-check` and the gate run
Then  both are green and no wire artifact changed (FR-023, FR-024).

## Accepted Risks

- **AR-1 A terminal resource restarts its read cursor.** Cleanup removes
  `peer_progress` and `sequence_counters`, so a read of a still-present
  terminal row starts at `0` and reports `last_seq = 0`. The alternative is a
  process-lifetime map.
- **AR-2 Fewer notifications.** An idle lane now receives two notifications
  per minute instead of fourteen. A host that counted on the force-flush
  cadence must use the keepalive interval.
- **AR-3 Coalescing latency.** An inline notification is delayed by up to the
  coalescing window (10 ms default).
- **AR-4 Approved defaults change behavior.** The read cap and the coalescing
  window are on by default; `0` restores the old behavior per process.
- **AR-5 Loom models are models.** The upstream tokio/loom conflict
  (`CI.md:77`) keeps the real structs out of loom; the models mirror the
  field layout.
- **AR-6 A read after serial close may error.** The port is removed; the
  error is the existing `INVALID_ARGUMENT` path.
- **AR-7 Cleanup is best-effort.** A transport failure during the final
  notification is logged and the close continues.
- **AR-8 A terminal that races a new open may close the new lane.** Resource
  ids are UUIDv7 and never reused, so a lane on the same URI is the same
  resource.

## Observability

No metric or span is added. The effect is visible as fewer notifications per
idle resource, non-zero `bytes_sent` on a delivered window, an empty
per-resource map set after a terminal, and a `SUB_LEAK_RISK` alert that no
longer fires for a closed resource. Conventions stay those of
`doc/arch/observability/observability.md`. The document is updated where its
metrics table states that the mux drain is never spawned and that the
per-lane counters never move.

## Clarifications

Answered on 2026-11-30 from the worktree of commit `5f10e3c`. Q-1, Q-2 and
Q-4 through Q-8 are settled below; Q-3 and Q-9 are plan decisions.

### Q-1 Every production caller of a terminal path

`LSP findReferences` was run on the free functions; trait methods in
`src/ports/` did not answer, so their call sites were found with a text search
and are marked as such.

- `broadcast_close` (`client.rs:1144`): incoming from
  `finish_open_channel` (`:661`), `exec_async_command` (`:727`),
  `run_with_cancellation_and_timeout` (`:762`), `handle_cancellation` (`:801`),
  `handle_timeout` (`:815`) and the PTY collector (`:929`).
- `flush_shell_buffer` (`russh_adapter.rs:1574`): incoming from the reader
  tail (`:1516`) and `handle_reader_msg` (`:1553`); the two unit tests call it
  directly (`:1996`, `:2070`).
- `flush_serial_buffer` (`serial/state.rs:635`): incoming from `on_read_chunk`
  (`:603`) and `flush_if_pending` (`:610`).
- `finalize_cancelled` / `finalize_completed` / `finalize_failed`
  (`sftp.rs:795`, `:813`, `:835`): incoming from `handle_transfer_result`
  (`:788-790`), itself called from `sftp_upload_streaming` (`:758`, `:775`)
  and the download twin (text).
- `apply_terminal_event` (`rsync_sync.rs:795`): incoming from
  `apply_progress_event` (`:784`), called by `pump_progress_events` (`:761`).
- `close_shell` (`russh_adapter.rs:784`): incoming from
  `CloseShellUseCase::execute` (`close_shell.rs:107`).
- `cancel` (`russh_adapter.rs:746`): incoming from
  `CancelCommandUseCase::drive_cancel_and_snapshot` (`cancel_command.rs:225`)
  and the two disconnect cascades (text, `disconnect_session.rs:235`,
  `disconnect_agent.rs:253`).
- `close_forward` (`russh_adapter.rs:890`): no caller (text);
  `close_session_forwards` (`:437`) is called from `disconnect` (`:695`).
- `disconnect` (`russh_adapter.rs:682`): incoming from
  `DisconnectSessionUseCase::execute` (`disconnect_session.rs:214`) and the
  agent cascade (text).

### Q-2 Exact cursor semantics under a cap

`resolve_start_offset` (`read_resource.rs:754-768`) and `slice_from`
(`:770-777`) define the start. The cap is applied to the slice after `start`.
The cursor becomes `start + returned_len`. `buffer_size` stays the full
length. `Auto` therefore advances monotonically and stops at the tail; an
explicit cursor does the same from its value. A start past the tail clamps to
the tail and returns empty.

### Q-3 Where the cap is applied — plan decision, render interaction fixed

Candidate sites: the use case (`read_shell`, `read_command`,
`forward_events_tail`), the serial short-circuit, or a shared helper in
`application/read_resource.rs`. The requirement is one constant and one
UTF-8-safe boundary helper; the plan picks the site and states whether the
`OutputStreamPort` gains a windowed snapshot.

The `COMMAND_BLOCK_CAP_BYTES` interaction is fixed here: the resolved value
of `SSH_RESOURCE_READ_MAX_BYTES` is passed to `render_command_body` and
`render_output_block`, and `0` maps to "no truncation". The command window is
split so stdout plus stderr never exceed the cap. Therefore the renderer never
truncates a byte outside the counted window, whether the cap is below 64 KiB,
above it, or `0`. The old constant remains only as the resolver default.

### Q-4 Why cleanup removes `sequence_counters` and `event_tails`

Both are per-resource and removed nowhere (`memory_registry.rs:142`, `:156`;
`legacy.rs:148`). The 008 feature deliberately left them (`spec.md:819-846`)
and recorded them as a defect. Keeping them until repository removal is not
bounded because command, transfer and session rows have no TTL consumer
(`session.md:209-210`). The accepted cost is AR-1.

### Q-5 Why `peer_progress` is removed on `sub_close`

`sub_close` is the consumer saying it is done with the lane. The cursor is
recomputed on the next read from `0`; leaving it would keep one entry per
`(peer, uri)` for the process lifetime. `sub_progress` follows the same rule.

### Q-6 What counts as activity for `auto_close`

A successful notification delivery to the lane (`LaneState::record_notify`,
`subscriber_lane.rs:271-273`) and a successful cursor advance from a read
(`advance_peer_byte_cursor`, `memory_registry.rs:877-881`). `sub_stats` and
`sub_list` do not reset the grace. A paused lane still expires.

### Q-7 How the zero-allocation property is proven

A `#[global_allocator]` in one integration test binary counts allocations
around the warm calls. The test warms the maps and asserts zero growth. The
plan must make the warm lookup borrow `&str`; nested per-kind maps are the
straightforward shape. The dirty flag and the byte counter share one
`FlushState` value in `bytes_since_flush`, so a warm write performs one map
lookup and no second key.

### Q-8 The buffer chunk shape — plan decision

The requirement is O(1) bytes copied per append, O(1) chunks dropped per
eviction and an O(1) snapshot. A chunk list behind the existing `ArcSwap`
satisfies it without `Mutex`. The plan picks the chunk size and whether a
windowed read is materialized from chunks.

### Q-9 The mux drain lifetime — plan decision

Either spawn the drain and keep the outbound receiver for the composition
lifetime, or bypass the queue for replay. The requirement is FR-020 and
NFR-009.

### Q-10 Which existing tests adapt

`research.md` §8 lists every file and line. No test is removed.

### Q-11 P-04/P-05 classification of the three new variables

Both are additions with a fixed default and a `0` escape. No existing
variable, default or clamp moves. The wire catalogue is untouched.

### Q-12 Error shape after a terminal

`sub_close` on an expired or ended lane answers `DomainError::SubNotFound`,
rendered as today (`tool_router.rs:878-882`). A read of a removed resource
answers the existing not-found error; a read of a still-present terminal row
answers `200` with `status` `completed`/`cancelled`/`failed`.

## Owner review

- The five-area split and this boundary were decided by the orchestrator under
  the owner's instruction to proceed and are registered here for review.
- The mechanisms listed in Q-3, Q-8 and Q-9 are plan decisions; ADR 0009
  records the drivers, the options and the constraints.
- The out-of-scope list names the defects already recorded in `session.md` so
  the next features can pick them up without a new measurement.

## Crew

- agent: implement-lead
