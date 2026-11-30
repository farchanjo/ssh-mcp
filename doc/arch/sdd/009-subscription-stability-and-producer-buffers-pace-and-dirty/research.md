# Research: Subscription Stability and Producer Buffers

Evidence for `spec.md` and `plan.md`. Every `file:line` was read from the
worktree of feature 009 at commit `5f10e3c` (`ci(release): build manifest from
asset digests`), which is the `master` tip the feature was branched from. The
LSP server answered `documentSymbol` and `workspaceSymbol` over the crate; the
Rust navigation below used those operations, and a text search is named where
the server did not answer a trait or a string. No production file changes in
this phase.

The measurements quoted as CPU, notification count and RSS were taken by the
orchestrator's probe on the session host; the log lines that back them are
listed where they apply. The reproduction tests for the lane lifetime, the
terminal paths and the buffer copies are **not in the tree**; they live in
`/var/tmp/ssh-mcp/sub-repro.patch` with its run log
`/var/tmp/ssh-mcp/sub-repro-run.log`. The reproduction tests for the debouncer
end and the registry release live in `/var/tmp/ssh-mcp/end-repro.patch` with
`/var/tmp/ssh-mcp/end-repro-run.log`.

## 1. Defect register

Each row is a verified defect. The line is the worktree line; the surrounding
function and its callers follow in the section named by the row.

| Id | Defect | Evidence |
| --- | --- | --- |
| A1 | The debouncer force-flush tick broadcasts with no dirty state and zero bytes | `src/adapters/subscription/memory_registry.rs:1034-1036`; `src/adapters/subscription/legacy.rs:590-592` |
| A2 | The debouncer keepalive tick is indistinguishable from a force flush because neither consults a dirty state | `memory_registry.rs:1037-1039`; `legacy.rs:593-595` |
| A3 | A threshold crossing during a debounce sleep produces a second, empty notification when the `waker` arm wakes | `memory_registry.rs:1024-1033`; `legacy.rs:580-589` |
| A4 | The `flush_now` arm has no cooldown and re-broadcasts on every threshold crossing | `memory_registry.rs:1024-1029`; `legacy.rs:580-585` |
| A5 | Nothing stops the task when the resource ends; the ticks run until an explicit close that never comes | `memory_registry.rs:1001-1042`; `legacy.rs:561-598` |
| B1 | No terminal path flushes pending bytes, closes lanes, drops peers or stops the debouncer | `client.rs:1054-1150`; `russh_adapter.rs:784-818`, `:1498-1527`; `sftp.rs:780-854`; `serial/state.rs:399-406`, `:573-629`; `rsync_sync.rs:754-813` |
| B2 | `ssh_disconnect` leaves the session health lane and its debouncer alive | `disconnect_session.rs:175-188`, `:243`, `:259`, `:280` |
| B3 | `ssh_disconnect_agent` duplicates the same cascade and spares the health lane | `disconnect_agent.rs:176-189`, `:261`, `:283`, `:311` |
| B4 | `SubscriptionLifetime::AutoClose` and `::Lease` are stored and never enforced | `subscriber_lane.rs:156`; read only at `:298`; `domain/subscription.rs:166-182` |
| B5 | Peer GC prunes the legacy registry and the `PeerTable` but never `MemoryRegistry::gc_closed_peers` and never closed-peer lanes | `legacy.rs:663-675`; `prod.rs:820-834`, `:866-877` |
| C1 | `resources/read` applies no per-call byte cap on shell output | `read_resource.rs:484-517`; render at `resource_handlers.rs:697-708` |
| C2 | `resources/read` applies no per-call byte cap on serial output | `resource_handlers.rs:409-447`; `serial/state.rs:439-447` |
| C3 | Command reads advance the cursor over bytes the render then truncates to 64 KiB per stream, so a cap above 64 KiB or `0` drops counted bytes | `read_resource.rs:538-546`; `resource_handlers.rs:393`, `:742-758` |
| C4 | `compensate_truncation` updates only the legacy singleton and never the `MemoryRegistry` cursors, so `?cursor=auto` stalls at `0` bytes after a wrap | `legacy.rs:372-384`; callers `client.rs:1068`, `:1105`, `russh_adapter.rs:1618-1620`; `MemoryRegistry` impl `memory_registry.rs:831-854` |
| C5 | Serial ring truncation compensates no cursor at all | `serial/state.rs:635-663` |
| D1 | `record_bytes_with_tail` allocates `format_uri` and a lane `Vec` on every packet even with no inline lane | `memory_registry.rs:792-823`; `lane_bridge.rs:259-281`, `:377-386` |
| D2 | The synchronous inline path sends one `notifications/ssh/output` per producer write | `lane_bridge.rs:377-386`, `:411-423`; measured 10,032 notifications and 428 MB of JSON in 5 s on `dd` |
| D3 | `peer_progress` is never removed by `sub_close` or by resource end | insertion `memory_registry.rs:397-409`, `:695-700`; removal only at `:552-556` |
| D4 | `bytes_since_flush` is lazily inserted on every producer write and survives when no task is later stopped | `memory_registry.rs:764-790`; removal only at `:331-345` |
| D5 | `sequence_counters` and `event_tails` are removed nowhere | `memory_registry.rs:142`, `:156`, `:435-446`, `:411-433`; readers `read_resource.rs:595`, `:632`, `:673`, `:716` |
| D6 | `SUBSCRIPTION_REGISTRY::sequence_counters` is removed nowhere | `legacy.rs:148`, `:201-213`, `:386-397` |
| D7 | Production never drains the lane mpsc; `sub_replay` enqueues into a queue nothing reads and the mux outbound receiver is dropped | `subscriber_lane.rs:861-888`; `lane_bridge.rs:449-476`; `channel_mux.rs:120-145`; `prod.rs:340-341` |
| E1 | `publish_stdout` / `publish_stderr` clone the whole command buffer on every 8 KiB publish | `client.rs:1054-1088`, `:1091-1122`; `async_command.rs:35-96`; measured 98%-107% CPU on a 5 s `dd` |
| E2 | `flush_shell_buffer` rebuilds and drains the whole 10 MiB history per SSH packet | `russh_adapter.rs:1396-1406`, `:1574-1623`; measured 36.3% CPU for 40 KB/s of 80-byte lines and +70 MB RSS |
| E3 | `flush_serial_buffer` repeats the same full copy and drain per read chunk | `serial/state.rs:635-651` |
| E4 | The buffer types are public and their `data` / `stdout` / `stderr` fields are used by tests and by the output adapter | `domain/ringbuffer.rs:11-12`; `russh_output.rs:124-153`; `tests/property/ringbuffer.rs:24-41` |

## 2. Area 1 — debouncer pacing, dirty gating, duplicate suppression and `flush_now` rate limiting

### 2.1 The task loop

Both registries run the same loop:

- `MemoryRegistry`: `debouncer_task` at `memory_registry.rs:1001`; the
  `tokio::select!` is `:1022-1040`; `biased;` at `:1023`; the four arms are
  `flush_now` `:1024`, `waker` `:1030`, force flush `:1034`, keepalive
  `:1037`.
- `SubscriptionRegistry`: `debouncer_task` at `legacy.rs:561`; the same
  biased order at `:578-596`.

`broadcast_and_reset` swaps the counter to zero and calls `broadcast`
(`memory_registry.rs:1044-1053`); `broadcast` loads the lane bridge and fans
out to lanes (`:1064-1067`), then snapshots peers (`:1070-1074`) and returns
early only when there are **no peers** (`:1075-1077`). A non-empty peer list is
not required for a broadcast to be observable: the lane bridge is called
first, so a lane receives the empty window even when the counter was zero.
`legacy_broadcast_and_reset` is the same shape (`legacy.rs:556-559`).

Consequences, in order:

1. The force-flush tick fires every `SSH_NOTIFY_FORCE_FLUSH_MS` (default
   5,000 ms) and broadcasts `bytes_added = 0`. With the default keepalive 30 s
   an idle lane sees 12 empty force-flush notifications per minute.
2. The keepalive tick is the only intended idle signal
   (`SSH_NOTIFY_KEEPALIVE_S`, default 30 s), and it fires empty by design, but
   nothing distinguishes it from a force flush on the wire.
3. A threshold crossing notifies `flush_now`. The `flush_now` arm swaps the
   counter and broadcasts. The `waker` notification may already be stored by
   the producer's `poke`; `Notify::notify_one` keeps one permit, so the next
   loop iteration takes the `waker` arm, sleeps the debounce window, swaps an
   already-zero counter and broadcasts a second identical notification. The
   two deliveries land in the same millisecond after the sleep.
4. `flush_now` has no cooldown. Under transport backpressure or sustained
   throughput each threshold crossing re-enters the arm immediately; the
   debounce window is never consulted on that path.

### 2.1a The dirty flag, not the byte count alone

Gating on `bytes > 0` is not sufficient. `record_bytes` returns before the
increment when `SSH_NOTIFY_FLUSH_BYTES = 0`
(`memory_registry.rs:766-768`), and many producers call `poke()` without
`record_bytes()`: `broadcast_close` (`client.rs:1144-1150`), the three
transfer terminal handlers (`sftp.rs:808`, `:830`, `:852`), the rsync
terminal path and every session event. Unit tests also call `poke()` on
purpose (`memory_registry.rs:1238-1241`, `legacy.rs:777-781`). A byte-count
gate would silence all of them.

The state therefore carries `dirty: AtomicBool` next to the counter, in one
`FlushState` value stored in `bytes_since_flush`:

- `poke()` stores `true` with `Release` before `notify_one` and lazily
  inserts the state when absent (so a poke with no task is remembered).
- `record_bytes()` stores `true` before the threshold-0 early return and
  before the increment, so bytes and threshold-0 writes both mark the state.
- `broadcast_and_reset` performs `dirty.swap(false, AcqRel)` and
  `bytes.swap(0, Relaxed)` on the same `Arc`, then broadcasts when
  `dirty || bytes > 0`.
- The keepalive calls the same reset and broadcasts unconditionally, so it
  also clears a pending flag.
- `remove_debouncer` removes the state entry, so a consumer stop starts the
  next consumer from clean state.

A stale permit left by a poke that another arm served sees
`dirty == false && bytes == 0` and stays silent. A genuine zero-byte poke
delivers once. The map keeps the `bytes_since_flush` name and shape, so the
008 assertion `reg.bytes_since_flush.len()` compiles unchanged; only the
value type grows the flag.

The counter is still incremented when the threshold is `0` (only the
threshold notification is skipped), so `bytes_added` and the lane `bytes_sent`
carry the real window.

### 2.2 Environment contract

The existing resolvers and their bounds are frozen by the published
configuration:

| Env var | Default | Clamp | Resolver |
| --- | --- | --- | --- |
| `SSH_NOTIFY_DEBOUNCE_MS` | `1_000` | `[5, 5_000]` | `config/internal/mod.rs:731-737` |
| `SSH_NOTIFY_FORCE_FLUSH_MS` | `5_000` | `[100, 60_000]` | `:744-750` |
| `SSH_NOTIFY_KEEPALIVE_S` | `30` | `[5, 300]` | `:815-821` |
| `SSH_NOTIFY_FLUSH_BYTES` | `65_536` | `0` disables, else `[1_024, 1_048_576]` | `:767-781` |

Three variables are added; all default to the new behavior and all have a `0`
escape:

| Env var | Default | Clamp | Consumer |
| --- | --- | --- | --- |
| `SSH_NOTIFY_FLUSH_NOW_MIN_MS` | `10` | `[0, 1_000]` | debouncer `flush_now` cooldown |
| `SSH_RESOURCE_READ_MAX_BYTES` | `65_536` | `[1_024, 1_048_576]` | `resources/read` cap |
| `SSH_INLINE_PUSH_COALESCE_MS` | `10` | `[0, 1_000]` | inline coalescing window |

Constants: `DEFAULT_NOTIFY_DEBOUNCE_MS` `:153`, `NOTIFY_DEBOUNCE_MS_MIN` `:155`,
`NOTIFY_DEBOUNCE_MS_MAX` `:157`, `DEFAULT_NOTIFY_FORCE_FLUSH_MS` `:160`,
`NOTIFY_FORCE_FLUSH_MS_MIN` `:162`, `NOTIFY_FORCE_FLUSH_MS_MAX` `:164`,
`DEFAULT_NOTIFY_FLUSH_BYTES` `:171`, `NOTIFY_FLUSH_BYTES_MIN` `:174`,
`NOTIFY_FLUSH_BYTES_MAX` `:176`, `DEFAULT_NOTIFY_KEEPALIVE_S` `:179`,
`NOTIFY_KEEPALIVE_S_MIN` `:181`, `NOTIFY_KEEPALIVE_S_MAX` `:183`. The
`bytesize` parser is `:788-808`.

P-04 freezes the defaults and the clamps: `doc/arch/memory/constitution.md:101-104`.
The three new knobs are additions, and the existing four keep their values.

### 2.3 Tests that pin the cadence

| Test | File:line | What it pins |
| --- | --- | --- |
| `record_bytes_does_not_fire_below_threshold` | `memory_registry.rs:1252` | 56 KiB under a 64 KiB threshold produces no flush |
| `record_bytes_fires_at_threshold_boundary` | `:1274` | the crossing wakes the task and the counter moves within 50 ms |
| `record_bytes_without_debouncer_is_noop` | `:1244` | a write with no task does not panic |
| `flush_bytes_threshold_getter_reports_default` | `:1300` | the resolved threshold is `0` or at least 1,024 |
| `assert_one_delivery` | `:2210` | a threshold-sized payload delivers an event within 4 s and the flush counter moves |
| `unsubscribe_clears_snapshot_and_progress` | `:1376` | an unsubscribe removes the entry |
| `per_resource_maps_keep_the_sequence_and_tail_after_a_stop` | `:2151` | eight open/close cycles leave the sequence and tail maps at eight |
| `scripts/conftest.py` | `:44-45` | the Python suites run with debounce 50 ms and force flush 250 ms |
| `test_s13_debounce_coalesces_rapid_writes` | `scripts/test_v47_subscriptions.py:863` | 50 writes collapse below a ceiling and stay at least 1 |
| `test_s14_force_flush_under_continuous_writes` | `:913` | 3 s of writes yield at least 2 and at most 80 notifications |
| `test_s15_keepalive_fires_after_idle` | `:965` | an idle URI still notifies within 8 s with a 2 s (clamped to 5 s) keepalive |
| `test_s20_progress_and_resources_updated_do_not_collide` | `:1154` | a 1,000 ms force flush still delivers before a 12 s deadline |
| `test_v51_flush_bytes.py` | `:42-43` | a 4 KiB threshold with a 5,000 ms debounce reaches the wire HINT |

Dirty gating must not break S14 or S15: the keepalive stays unconditional, and
the force flush must still deliver when bytes are pending. It removes the 12
empty force flushes per idle minute.

The rate limit must keep `record_bytes_fires_at_threshold_boundary` below its
50 ms sleep. A 10 ms floor leaves a 5x margin and still bounds a storm to 100
broadcasts per second.

## 3. Area 2 — lifetime enforcement, resource end and peer GC

### 3.1 The lifetime value is inert

`SubscriptionLifetime` is declared at `domain/subscription.rs:166-182` with
three variants: `Manual`, `AutoClose { grace_ms }`, `Lease { ttl_secs }`.
`LaneState::lifetime` is `subscriber_lane.rs:156`; `LaneState::build` copies
`policy.lifetime` at `:246`; `summary` reads it at `:298`. Nothing else reads
it: `rg 'lifetime'` over `src/adapters/subscription` returns only those three
sites and the policy struct. `SubscribeUseCase::execute` consumes
`req.lifetime`, copies it into `LanePolicy` (`subscription_admin.rs:216-224`)
and echoes it in `SubscribeOutcome` (`:166-174`); `grace_ms_from` only computes
the echo (`:206-211`). The wire already carries the knobs: `SubOpenArgs`
(`infra/mcp/args/subscription.rs:68-107`), defaults `auto_close → 2_000 ms` and
`lease → 60 s` (`tool_router.rs:1342-1356`), and the renderer emits the
lifetime label (`infra/mcp/render/subscription.rs:205-210`).

The reproduction `...::auto_close_lane_is_reaped_after_grace_window` fails and
`...::lease_lane_outlives_its_ttl` passes while pinning that a 1 s lease is
still present after 1.1 s (`/var/tmp/ssh-mcp/sub-repro.patch`,
`sub-repro-run.log`).

### 3.2 Terminal paths and what each does today

| Path | Site | Today |
| --- | --- | --- |
| command completed | `client.rs:757-764` | flush staging buffers (`:756`), `channel.close()`, `broadcast_close` (`:762`), status `Completed` (`:763`) |
| command failed (open/exec) | `:659-663`, `:720-731`, `:925-931` | `broadcast_close`, status `Failed` |
| command cancelled | `:781-803` | close, drain, `broadcast_close`, status `Cancelled` |
| command timeout | `:806-817` | close, `broadcast_close`, status `Completed` |
| command status watcher | `russh_adapter.rs:577-640` | writes the terminal repository status through the sink (`:614-640`) |
| shell close | `russh_adapter.rs:784-818` | `try_send(Close)`, cancel, `mark_closed`, unregister |
| remote shell EOF / close | `:1498-1527`, `:1566` | breaks the reader; flushes the local tail (`:1511-1526`); leaves the row `Running` |
| transfer terminal | `sftp.rs:780-854` | sends the terminal status and progress frame, `poke`s (`:808`, `:830`, `:852`) |
| serial close | `serial/state.rs:399-406` | removes the port, cancels, clears serial cursors |
| serial reader EOF / error | `:573-595`, `:625-629` | flushes the pending tail (`:593`), cancels, removes the port, clears cursors |
| rsync terminal | `rsync_sync.rs:754-813` | flips the session status (`:769`, `:773`, `:798`, `:802`); no registry call |
| session disconnect | `disconnect_session.rs:202-222` | aborts transfers, closes shells, cancels commands, removes the session, disconnects |
| agent disconnect | `disconnect_agent.rs:200-221` | same cascade per session |
| forward close | `russh_adapter.rs:890-897` | cancel and abort; no caller |
| session forwards on disconnect | `:437-450`, `:695` | cancels and aborts every forward of the session |
| peer GC | `legacy.rs:663-675` | drops legacy subscriptions and `PeerTable` entries |

No row flushes the debouncer, closes a lane, drops a peer subscription or
removes per-resource state. The command driver and the shell reader both flush
the resource ring, so the bytes are readable; only the wake-up is missing.

### 3.3 The health lane and the cascades

`DisconnectSessionUseCase::close_lanes_for_resource` (`disconnect_session.rs:175-188`)
lists every lane and filters by `resource_id`; `cancel_session_commands`
(`:230-247`), `close_session_shells` (`:252-263`) and the transfer abort
(`:265-281`) call it. `purge_session_entry` (~`:290-340`) removes the session
row. No call passes the session id, so `session://<id>/health` survives.
`DisconnectAgentUseCase` duplicates the helper (`disconnect_agent.rs:176-189`,
calls at `:261`, `:283`, `:311`) with the same gap. The two tests
`session_cascade_stops_child_debouncers_and_spares_the_health_one`
(`disconnect_session.rs:859-901`) and
`agent_cascade_stops_child_debouncers_and_spares_the_health_one`
(`disconnect_agent.rs:851-...`) assert the survival today.

### 3.4 Peer GC

`spawn_peer_gc` (`legacy.rs:635-659`) ticks `run_peer_gc_tick` (`:663-675`),
which calls `SUBSCRIPTION_REGISTRY.gc_closed_peers()` (`:664`) and
`PeerTable::gc_closed_peers_with` (`:665-671`). It never reaches
`MemoryRegistry::gc_closed_peers` (`memory_registry.rs:883-898`) and never
closes a lane whose `LaneState.peer` is closed. The production spawn sites are
`prod.rs:833` (HTTP, no table) and `:871-876` (stdio). `PeerGcUseCase`
(`application/peer_gc.rs:68-71`) is constructed at `prod.rs:526` and has no
reader (`session.md:182-191`).

### 3.5 Layer boundary and cycle constraint

P-01 (`doc/arch/memory/constitution.md:89-91`) forbids an adapter importing
`crate::application` and forbids an adapter calling another adapter directly;
the call crosses a port, a use case or a composition-installed sink. Feature
008 installed the lane presence query and the close sink through
`install_lane_lifetime` (`lane_bridge.rs:552-572`), both weak. Feature 005
measured that an adapter-owned strong sink retains the adapter
(`doc/arch/sdd/005-subscription-pause-delivery/research.md:46-70`; the release
test is `lane_bridge.rs:1275-1290`). Any new link must keep one side weak and
must not form `registry → bridge → adapter → registry`.

The terminal paths are three different layers:

- application use cases (`close_shell.rs:102-114`, `cancel_command.rs:179-206`,
  `disconnect_*.rs`, `rsync_sync.rs`);
- adapter internals (`client.rs`, `russh_adapter.rs`, `sftp.rs`,
  `serial/state.rs`) that already call the process-wide
  `SUBSCRIPTION_REGISTRY` through the `ProducerForwarder` port
  (`legacy.rs:442-464`, `ports/notifier.rs:100-127`);
- the composition root, which is the only place allowed to know both adapters.

The existing `ProducerForwarder` is the narrowest seam already installed on
every producer path (`prod.rs:537-539`). Extending it with a resource-end call
and a truncation-compensation call keeps the adapter dependency at one port and
avoids a new global. The lane close is reachable through the existing
`LaneNotifierBridge` installed on the registry (`memory_registry.rs:187`,
`prod.rs:357-361`); its implementation already holds the lane adapter
(`lane_bridge.rs:99`). The end task must hold `Weak`/short-lived `Arc` only.

### 3.6 Tests that constrain the change

| Test | File:line | Constraint |
| --- | --- | --- |
| `session_cascade_stops_child_debouncers_and_spares_the_health_one` | `disconnect_session.rs:859` | the health assertion flips |
| `agent_cascade_stops_child_debouncers_and_spares_the_health_one` | `disconnect_agent.rs:851` | same |
| `unsubscribe_closes_lane_and_returns_uri` | `subscription_admin.rs:829` | `sub_close` still removes the lane |
| `unsubscribe_unknown_returns_sub_not_found` | `:862` | an unknown id still answers `SubNotFound` |
| `unsubscribe_outcome_carries_uri_when_lane_known` | `:1421` | the outcome still echoes the URI |
| `close_lane_then_again_returns_sub_not_found` | `subscriber_lane.rs:965` | the second close of an auto-closed lane is `SubNotFound` |
| `open_lane_enforces_max_per_uri` / `_total` | `:1138`, `:1171` | cap refusals are unchanged |
| `adapter_and_bridge_are_released_after_drop` | `lane_bridge.rs:1275` | no strong cycle |
| `refused_sub_open_leaves_no_lane_and_no_debouncer` | `subscription_admin.rs:1829` | a refused open leaves nothing |
| `subscribe_unknown_shell_is_refused` | `subscription_admin.rs` (`subscribe_unknown_*`) | the guard stays before the open |
| `test_s11_subscribe_then_close_drops_gracefully` | `scripts/test_v47_subscriptions.py:763` | a read after close either errors not-found or reports `closed`/`completed`/`ok`/`open` with non-decreasing `last_seq` |
| `tests/chaos_inline_push.rs` lane lifecycle | `:221`, `:406`, `:447` | open/close keep working |
| `tests/v5_smoke.rs` sub_open calls | `:88`, `:577`, `:688`, `:786`, `:910` | sub_open keeps its shape |

## 4. Area 3 — bounded `resources/read` and truncation forwarding

### 4.1 Read path

`read_resource_impl` (`resource_handlers.rs:360-389`) short-circuits serial
first (`:377-379`), then calls `ReadResourceUseCase::execute` and renders the
outcome (`:388`). The shell, command, transfer, session and forward branches
are dispatched in `read_resource.rs:432-481`.

`read_shell` (`read_resource.rs:484-517`) loads the whole snapshot
(`:502`), resolves the start (`:504`), slices from start to end (`:505`),
copies the slice into `Bytes` (`:511`) and advances the peer cursor to
`start + slice.len()` (`:506-507`). There is no upper bound: a 10 MiB shell
history returns 10,485,760 bytes in one `TextResourceContents` and one
JSON-RPC line. The shell default cap is 10 MiB
(`russh_adapter.rs:1389`; `config/internal/mod.rs:93`).

`read_command` (`read_resource.rs:519-557`) has the same shape over the
concatenated stdout+stderr (`:538-546`), and `split_combined_slice`
(`:563-578`) slices both. The renderer then truncates each stream to
`COMMAND_BLOCK_CAP_BYTES = 64 * 1024` (`resource_handlers.rs:393`,
`:742-758`) with `truncate_utf8_safe_tail`, while the cursor already advanced
over every delivered byte. The head of a window larger than 64 KiB is
therefore rendered away and never re-delivered.

The fix makes the resolved `SSH_RESOURCE_READ_MAX_BYTES` the single cap:
`read_command` splits the combined window so stdout plus stderr never exceed
it, and `render_command_body` receives the same value, with `0` mapped to "no
truncation". The old constant stays as the resolver default, so the default
render is byte-identical. A cap above 64 KiB, or `0`, delivers the whole
window the cursor counted; a smaller cap bounds both the window and the
render.

`try_serial_read` (`resource_handlers.rs:409-447`) reads from the serial
cursor to the tail (`:422`), advances the cursor (`:428`) and returns the whole
slice (`:429-446`). The serial default cap is 1 MiB (`serial/state.rs:51`).

`forward_events_tail` (`read_resource.rs:707-730`) is bounded by
`FORWARD_EVENT_TAIL_CAP = 64 * 1024` (`memory_registry.rs:115`).

### 4.2 Cursor semantics

`resolve_start_offset` (`read_resource.rs:754-768`) treats `Snapshot` as `0`,
`Auto` as the stored peer cursor clamped to the buffer length, and `At(n)` as
`n` clamped. `slice_from` (`:770-777`) returns an empty slice past the end.
The tests pin the exact behaviour:

- `read_shell_returns_buffer_slice_and_advances_cursor` (`:1128`) asserts the
  full 11-byte payload and cursor 11;
- `read_shell_with_auto_cursor_returns_only_fresh_bytes` (`:1168`) asserts the
  second auto read returns only the appended bytes and cursor 16;
- `read_shell_with_explicit_cursor_overrides_registry_state` (`:1203`)
  asserts `?cursor=6` returns `world` and cursor 11;
- `read_command_concatenates_stdout_and_stderr_lengths` (`:1239`) asserts the
  combined length and cursor 5;
- `read_command_second_auto_poll_with_no_new_bytes_returns_empty` (`:1272`)
  asserts the second poll is empty with cursor 5;
- `read_command_cursor_landing_inside_stderr_slices_only_remaining_stderr`
  (`:1307`) asserts a cursor inside stderr slices only the remainder.

A cap must keep all six. The rule that does is: advance the cursor by the
bytes the read actually returned, never by the unread remainder. `Auto` then
walks the backlog one window per call, and an empty tail leaves the cursor
where it was.

### 4.3 The truncation stall

`SubscriptionRegistry::compensate_truncation` (`legacy.rs:372-384`) walks
`peer_progress` and subtracts the dropped count. The caller sites are the
command publisher (`client.rs:1064-1069`, `:1101-1106`) and the shell flush
(`russh_adapter.rs:1614-1620`). `MemoryRegistry::compensate_truncation`
(`memory_registry.rs:831-854`) does the same walk over its own two maps but is
called only by tests. Production reads for shell and command use
`SubscriberRegistryPort::peer_byte_cursor` / `advance_peer_byte_cursor`
(`read_resource.rs:763-765`, `:507`, `:546`), which resolve to the
`MemoryRegistry` (`prod.rs:503-511`). After the ring wraps, the legacy cursors
are decremented and the `MemoryRegistry` cursors keep their old, too-high
value; `resolve_start_offset` clamps to `buffer_len`, so every auto read
starts at the end and returns zero bytes forever.

The fix is a forwarder method that mirrors the legacy compensation into the
hexagonal registry. The `ProducerForwarder` trait (`ports/notifier.rs:100-127`)
already has the default-method pattern for the byte-tail variant (`:114-126`),
so a defaulted `forward_compensate_truncation` keeps the fakes unchanged.

Serial keeps a separate cursor cache (`serial/state.rs:461-496`) because the
read short-circuit cannot reach the registry (comment `:452-459`). The serial
flush (`:635-663`) never compensates it. It needs its own decrement on every
dropped byte.

### 4.4 Tests that constrain the cap

| Test | File:line | Constraint |
| --- | --- | --- |
| `read_resource_shell_returns_bytes_and_meta` | `resource_handlers.rs:870` | small payload renders verbatim with the five meta keys |
| `read_resource_command_returns_block_payload_with_meta` | `:902` | both blocks render with the nonce |
| `read_resource_transfer_returns_json_payload_and_meta` | `:941` | snapshot kinds keep `kind`/`last_seq`/`status` and no cursor |
| `compensate_truncation_decrements_matching_uri_only` | `memory_registry.rs:1314`, `legacy.rs:720` | only the matching URI is decremented |
| `compensate_truncation_saturates_at_zero` | `memory_registry.rs:1331`, `legacy.rs:737` | saturating floor |
| `compensate_truncation_zero_dropped_is_noop` | `memory_registry.rs:1340`, `legacy.rs:746` | zero is a no-op |
| `compensate_truncation_decrements_sub_progress_index` | `memory_registry.rs:1595` | the `(sub_id, uri)` index moves too |
| `compensate_truncation_saturates_sub_cursor_at_zero` | `:1605` | saturating floor on the sub index |
| `test_s01_shell_subscribe_cursor_auto_delivers_fresh_bytes` | `scripts/test_v47_subscriptions.py:280` | no replay of consumed bytes |
| `test_s07_one_peer_multiple_uri_subscribes_independent_streams` | `:593` | per-URI cursors do not cross |
| `test_s11_subscribe_then_close_drops_gracefully` | `:763` | post-close read stays clean |
| `test_s12_meta_envelope_keys_present_per_scheme` | `:812` | meta keys per scheme |
| `test_s19_structured_content_meta_cross_link` | `:1117` | shell meta carries `cursor`/`buffer_size`/`last_seq` |
| `test_resources_read_shell_output_with_auto_cursor` | `scripts/test_resources.py:87` | auto read returns the marker |
| truncation invariants | `scripts/test_resources.py:185-241` | cursor non-decreasing, `buffer_size > 0`, `last_seq >= 0` |

## 5. Area 4 — inline fast path, coalescing and leaks

### 5.1 Per-packet cost with no inline lane

`MemoryRegistry::record_bytes_with_tail` (`memory_registry.rs:792-823`):

1. loads the bridge `ArcSwap` (`:807`);
2. when a bridge is installed, `format_uri(kind, resource_id)` allocates a
   `String` (`:809`; `format_uri` at `:940-957`);
3. `bridge.notify_lanes_inline(&uri, bytes_added)` (`:810`) reaches
   `dispatch_inline_now` (`lane_bridge.rs:377-386`);
4. `prepare_inline_dispatch` (`:259-281`) calls
   `lanes_for_uri_public(uri)` (`:263`), which allocates a `Vec` in
   `snapshot_lanes_for_uri` (`subscriber_lane.rs:453-461`), and each lane
   `compose_inline_payload` returns an empty `Vec` when `inline_push` is false
   (`lane_bridge.rs:185-190`);
5. `record_bytes` (`memory_registry.rs:764-790`) builds
   `(ResourceKind, String)` (`:769`) and looks it up in `bytes_since_flush`.

The default host (Claude Code) never negotiates `inline_push`, so steps 2-4
are pure waste on every SSH packet. `next_seq` and `poke` in the same producer
functions allocate their key the same way (`:747-750`, `:758-762`).

The lane adapter knows the opt-in state on `LaneState.inline_push`
(`subscriber_lane.rs:172`), flipped by `set_inline_push` (`:281-283`) from
`subscribe_admin.rs:184-190` after the capability check (`:192-203`). A
lock-free `AtomicUsize` counter on the adapter, incremented on the false→true
transition and decremented in `remove_lane` (`:560-570`) and on a true→false
flip, gives an O(1) gate. The bridge exposes it and `record_bytes_with_tail`
returns before `format_uri` when it is zero. The hot maps must also stop
allocating on a hit: nested keys (`DashMap<ResourceKind, DashMap<String, _>>`)
let `get(&kind)?.get(resource_id)` borrow `&str` and allocate only on insert.

### 5.2 Inline coalescing

`dispatch_inline_now` (`lane_bridge.rs:377-386`) mints one `InlineDispatch`
per lane per write and `enqueue_dispatch` (`:411-423`) `try_send`s it; a
full channel drops the newest with a debug line. The per-URI consumer
(`run_inline_consumer`, `:449-476`) `recv`s and `ship_one`s each item, so the
notification rate equals the producer write rate. On a 5 s `dd` the probe
measured 10,032 notifications and 428 MB of JSON.

The wire shape is `InlinePayload` (`domain/inline_payload.rs:44-80`): `sub_id`,
`uri`, monotonic `seq`, `cursor_after`, `bytes`, `truncated`. `split`
(`:129-155`) produces contiguous fragments with increasing `seq` and
`cursor_after`; `compose_inline_payload` reserves exactly `fragments.len()`
sequence slots (`lane_bridge.rs:191-214`). Coalescing must preserve both
properties.

The synchronous producer hook is the only path that needs pacing: the async
`notify_lanes_inline_bytes` (`:240-249`) is driven by tests and by the
`v5_smoke` round trip (`tests/v5_smoke.rs:833-955`), which expects one
fragment after a 10 ms sleep. Coalescing can therefore live entirely in the
sync path: the channel carries raw byte windows, and the single consumer
concatenates the windows it can dequeue inside a bounded window before it
composes per lane and ships. Ordering is the channel's FIFO order; `seq` and
`cursor_after` are minted at flush time, after concatenation, so they stay
monotonic and gap-free. A paused lane is skipped at ship time
(`ship_one`, `:485-488`) as today.

The tests that must adapt are the sync-path ones:
`back_to_back_inline_writes_delivered_in_seq_order` (`:870-911`, asserts two
events for two writes) and
`prepare_inline_dispatch_mints_seq_and_cursor_in_producer_order` (`:836-867`,
calls the helper directly). The async-path tests
(`chaos_inline_fragments_under_concurrent_compose`,
`tests/chaos_inline_push.rs:484-518`) stay byte-identical.

### 5.3 Leaks

- `peer_progress` (`memory_registry.rs:134`) is inserted by `peer_progress`
  (`:397-409`) and by `insert_subscriber` (`:695-697`). It is removed only by
  `unsubscribe_sync` (`:552-556`). `sub_close` does not reach that path, and
  no terminal path does either.
- `sub_progress` (`:138`) is inserted by `insert_subscriber` (`:698-700`) and
  removed by `unsubscribe_sync` (`:554-556`) only.
- `bytes_since_flush` (`:155`) is lazily inserted by `record_bytes` (`:774-779`)
  and removed by `remove_debouncer` (`:341-344`), which runs only from
  `release_if_idle_uri` (`:307-329`), which runs only on an unsubscribe or a
  lane close. A resource that ends without either keeps the entry.
- `sequence_counters` (`:142`) and `event_tails` (`:156`) have no removal site;
  `stop`/`release` do not touch them. The 008 fate table named this and left it
  out of scope (`doc/arch/sdd/008-debouncer-consumer-lifetime/spec.md:819-846`).
  Feature 009 keeps that split: `release_if_idle_uri` (consumer stop) still
  keeps both maps so 008's
  `per_resource_maps_keep_the_sequence_and_tail_after_a_stop` stays unchanged;
  only `resource_end` (terminal resource) removes them.
- `SUBSCRIPTION_REGISTRY::sequence_counters` (`legacy.rs:148`) has no removal
  site either; `stop_debouncer` (`:427-435`) removes only the three wakeup
  maps.

The readers of the two data maps are `read_resource.rs:595`, `:632`, `:673`
(`current_seq`) and `:716` (`tail_snapshot`). Removing them at resource end
resets `_meta.last_seq` to `0` for a later read of a still-present row and
starts `?cursor=auto` at `0`. Both are accepted and recorded as risks in
`spec.md`.

### 5.4 The undrained lane queue

`sub_replay` sends `LaneMsg::Snapshot` into `lane.tx` (`subscriber_lane.rs:880-883`).
`SubscriberLaneAdapter::produce` (`:424-434`) is the only caller of
`lane_dispatch`, and production never calls `produce`: the fan-out uses
`LaneFanoutBridge` (`lane_bridge.rs:227-349`). `ChannelMuxAdapter::spawn_drain`
(`channel_mux.rs:120-123`) has test-only callers, and `prod.rs:340-341` binds
the outbound receiver to `_mux_outbound_rx`, dropped when `build_use_cases`
returns. The observability document states the same
(`doc/arch/observability/observability.md:72`, metrics table; restated at
`:91`).

Consequences: `sub_replay` still answers OK but the marker stays in the mpsc;
after `SSH_LANE_BUFFER` (default 1,024, `config/internal/mod.rs:186`)
replays the queue is full and `try_send` silently fails; `queue_depth` and
`lagged_drops` read `0` because only `lane_dispatch` stamps them
(`subscriber_lane.rs:587-589`). The reproduction is
`...::replay_from_cursor_enqueues_a_snapshot_for_the_consumer` and
`...::sub_replay_answers_ok_into_a_lane_queue_nothing_drains`
(`/var/tmp/ssh-mcp/sub-repro.patch`; `session.md:138-151`).

The plan may either spawn the mux drain and keep its outbound receiver alive
for the composition lifetime, or bypass the queue for replay. The requirement
is that a replay is observable to the consumer and that no per-composition task
outlives the composition.

## 6. Area 5 — producer rolling buffers

### 6.1 Command path

`RunningCommand.output_history` is `Arc<ArcSwap<OutputBuffer>>`
(`async_command.rs:156`). The reader task owns a `CollectBuffers` staging
struct (`client.rs:971-977`); `process_channel_msg` accumulates 8 KiB
(`FLUSH_THRESHOLD`, `:937`) before `publish_stdout` (`:1054-1088`) or
`publish_stderr` (`:1091-1122`). Each publish:

1. copies the new chunk (`:1060`, `:1097`);
2. appends into the owned `OutputBuffer` and drains the head
   (`async_command.rs:71-96`);
3. `command.output_history.store(Arc::new(owned.clone()))` (`:1070`,
   `:1107`), which clones both `Vec<u8>` buffers, up to 10 MiB each
   (`config/internal/mod.rs:97`);
4. allocates a sequence, sends the broadcast frame, pokes and records bytes.

At 10 MiB of buffer and 8 KiB per publish the copy is 1,280x the new data.
The probe measured 98%-107% CPU for 5 s of `dd`.

`OutputBuffer` is public and re-exported (`domain/ringbuffer.rs:11`); tests
use `stdout`/`stderr` as `Vec<u8>` (`async_command.rs:236-328`), and
`russh_output.rs:124-127` copies them into `Bytes`.

### 6.2 Shell path

`RunningShell.history` is `Arc<ArcSwap<RingBuffer>>` (`internal/shell.rs:107`).
`flush_shell_buffer` (`russh_adapter.rs:1574-1623`) uses
`history.rcu(|current| { combined = Vec::with_capacity(current.len + chunk.len);
extend current; extend chunk; drain excess; RingBuffer { data: Bytes::from(combined) } })`.
`SHELL_FLUSH_THRESHOLD` is `1` byte (`:1406`), so the whole history is copied
and drained on every PTY frame. The probe measured 36.3% CPU for 40 KB/s of
80-byte lines and +70 MB RSS. `RingBuffer` is public (`domain/ringbuffer.rs:12`);
its `data: Bytes` field is read by tests and by `russh_output.rs:146-147`.

### 6.3 Serial path

`SerialPortState.history` is the same `ArcSwap<RingBuffer>` (`serial/state.rs:383`).
`flush_serial_buffer` (`:635-663`) repeats the full `rcu` copy and drain. The
serial flush threshold is 4 KiB (`:46`) and the default cap 1 MiB (`:51`).

### 6.4 Target shape

A snapshot type over a list of immutable `Bytes` chunks:

- append is a push of the new chunk (O(1) bytes copied, O(chunks) pointer work);
- eviction drops whole chunks from the head (O(chunks) pointer work, no byte
  copy);
- a snapshot is an `Arc` clone of the chunk list (O(1));
- materializing a read window copies only the requested bytes.

`ArcSwap` stays the publication primitive, so P-02 holds: no `Mutex` and no
`RwLock` in either state type. `produced_total` (`internal/shell.rs:128`)
stays monotonic and is incremented before eviction. The runtime
`max_buffer_size` atomic (`:121`) stays honoured. The 10 MiB and 1 MiB
defaults and the per-call `max_buffer_size` override
(`russh_adapter.rs:1302`) stay.

The tests that construct the types directly must adapt:
`flush_shell_buffer_honours_supplied_cap_with_head_truncation`
(`russh_adapter.rs:1987-2028`), the pre-fix baseline (`:2062-2096`),
`tests/property/ringbuffer.rs:12-42`, `domain/ringbuffer.rs:15-40`,
`internal/shell.rs:204-242`, `async_command.rs:236-328`, and
`russh_output.rs:297-423`. They keep their assertions; only the field access
changes to a window/materialization method.

Loom models go in `tests/lockfree_invariants.rs` (`#![cfg(loom)]` at `:31`):
one writer appending and evicting while one reader snapshots; the reader must
observe a prefix-consistent, fully formed snapshot whose length never exceeds
the cap. The existing model style is `RingHistory` (`:50-117`).

## 7. Wire and environment preservation

P-04 (`doc/arch/memory/constitution.md:101-104`) freezes the MCP surface and
names the two exact-string render tests:
`src/infra/mcp/helpers/output.rs::tests::render_output_block_with_content`
(`output.rs:245-248`) and
`src/infra/mcp/render/connection.rs::tests::disconnect_render_emits_block`
(`connection.rs:881-890`). P-05 (`constitution.md:105-108`) allows additions
only. The feature adds three environment variables and no tool, argument or
notification method:

- `SSH_NOTIFY_FLUSH_NOW_MIN_MS`, default `10`, `0` disables, clamp
  `[0, 1_000]`;
- `SSH_RESOURCE_READ_MAX_BYTES`, default `65_536`, `0` disables, clamp
  `[1_024, 1_048_576]`;
- `SSH_INLINE_PUSH_COALESCE_MS`, default `10`, `0` disables, clamp `[0, 1_000]`.

The four existing notification variables keep their defaults and clamps. No
response key, status value, mime type, error code, URI scheme or tool
description changes. `make tools-export-check` must stay `unchanged`.

The read cap changes the size of an existing response, not its shape. Every
`_meta` key stays; only the number of bytes per call is bounded and the cursor
advances by the returned count.

## 8. Test fate table

No test is removed. Tests whose subject changes are adapted in place.

| Test | File:line | Fate |
| --- | --- | --- |
| `record_bytes_fires_at_threshold_boundary` | `memory_registry.rs:1274` | kept; the floor is now measured against the cooldown |
| `record_bytes_does_not_fire_below_threshold` | `:1252` | kept |
| `assert_one_delivery` | `:2210` | kept; a single delivery is asserted |
| `per_resource_maps_keep_the_sequence_and_tail_after_a_stop` | `:2151` | kept unchanged: a consumer stop (`release_if_idle_uri`) still keeps both maps; only a terminal `resource_end` removes them (new `resource_end_removes_every_per_resource_map`) |
| `session_cascade_stops_child_debouncers_and_spares_the_health_one` | `disconnect_session.rs:859` | renamed `..._and_closes_the_health_one`; the assertions flip |
| `agent_cascade_stops_child_debouncers_and_spares_the_health_one` | `disconnect_agent.rs:851` | same |
| `read_shell_returns_buffer_slice_and_advances_cursor` | `read_resource.rs:1128` | kept (payload below the cap) |
| `read_shell_with_auto_cursor_returns_only_fresh_bytes` | `:1168` | kept |
| `read_shell_with_explicit_cursor_overrides_registry_state` | `:1203` | kept |
| `read_command_concatenates_stdout_and_stderr_lengths` | `:1239` | kept |
| `read_command_second_auto_poll_with_no_new_bytes_returns_empty` | `:1272` | kept |
| `read_command_cursor_landing_inside_stderr_slices_only_remaining_stderr` | `:1307` | kept |
| `read_resource_shell_returns_bytes_and_meta` | `resource_handlers.rs:870` | kept |
| `read_resource_command_returns_block_payload_with_meta` | `:902` | kept |
| `compensate_truncation_*` (six tests) | `memory_registry.rs:1314-1346`, `:1595-1613`; `legacy.rs:720-752`, `:840-856` | kept; a forwarding assertion is added |
| `back_to_back_inline_writes_delivered_in_seq_order` | `lane_bridge.rs:870` | adapted: assert concatenated bytes and monotonic seq/cursor |
| `prepare_inline_dispatch_mints_seq_and_cursor_in_producer_order` | `:836` | adapted to the consumer-side helper |
| `chaos_inline_fragments_under_concurrent_compose` | `tests/chaos_inline_push.rs:484` | kept (async path unchanged) |
| `t_inline_push_record_bytes_with_tail_round_trip` | `tests/v5_smoke.rs:833` | kept (async path unchanged) |
| `flush_shell_buffer_honours_supplied_cap_with_head_truncation` | `russh_adapter.rs:1987` | adapted to the snapshot accessor |
| `flush_shell_buffer_pre_fix_baseline_with_oversized_cap_does_not_truncate` | `:2062` | adapted |
| `prop_ring_buffer_drop_preserves_monotonicity` | `tests/property/ringbuffer.rs:20` | adapted |
| `prop_ring_buffer_clone_shares_payload` | `:37` | adapted |
| `ring_buffer_default_is_empty`, `ring_buffer_clone_shares_payload`, `output_buffer_default_is_empty` | `domain/ringbuffer.rs:17-40` | adapted |
| `test_running_shell_new_has_lock_free_state` | `internal/shell.rs:223` | adapted |
| `test_arc_swap_output_history_is_lock_free` | `async_command.rs:354` | adapted |
| `snapshot_*` in `russh_output.rs` | `:275-423` | adapted to materialization |
| `test_s07_...` | `scripts/test_v47_subscriptions.py:593` | kept; the flake note stays |
| `test_s11_...` | `:763` | kept; post-close read semantics are preserved |

New tests named by `spec.md` cover: dirty gating (including the zero-byte
poke and the zero threshold), one-notification-per-window, the cooldown,
terminal flush/close per path, health-lane close, lifetime expiry, peer GC,
read caps, command render at and above 64 KiB and at `0`, pagination without
skip, truncation forwarding, the zero-allocation fast path, coalescing order,
map cleanup, mux drain, and the chunked buffer (unit, property and loom).

### Tests of `/var/tmp/ssh-mcp/end-repro.patch`

The measurement patch is **not in the tree**. It holds the terminal defects
that feature 008 left out of scope (`doc/arch/sdd/008-debouncer-consumer-lifetime/spec.md:265-290`).
Each test has one fate:

| Patch test | File in the patch | Fate |
| --- | --- | --- |
| `closing_the_shell_leaves_its_lane_open` | `src/application/subscription_admin.rs` | adapted: asserts the lane is gone after `sub_close` |
| `completed_command_leaves_its_lane_open` | `src/application/subscription_admin.rs` | adapted: asserts the lane is gone after completion |
| `command_completion_does_not_flush_pending_bytes_before_the_terminal_write` | `src/application/subscription_admin.rs` | adapted: asserts the final notification is delivered before the terminal |
| `shell_close_does_not_flush_pending_bytes_before_the_terminal_write` | `src/application/subscription_admin.rs` | adapted: same for the shell close |
| `open_and_end_cycles_leak_one_lane_each_until_the_cap_refuses` | `src/application/subscription_admin.rs` | adapted: the ninth open succeeds after eight ended cycles |
| `open_and_end_cycles_exhaust_the_global_cap` | `src/application/subscription_admin.rs` | adapted: the global cap is not reached |
| `session_disconnect_closes_command_shell_and_transfer_lanes_but_not_health` | `src/application/subscription_admin.rs` | adapted and renamed: the health lane closes too |
| `agent_disconnect_uses_the_same_cascade_and_spares_the_health_lane` | `src/application/disconnect_agent.rs` | adapted and renamed: same |
| `close_lanes_for_resource_scans_the_whole_lane_list` | `src/application/disconnect_session.rs` | kept; the scan cost is unchanged |
| `session_cascade_stops_child_debouncers_and_spares_the_health_one` | `src/application/disconnect_session.rs` | adapted and renamed: the health debouncer stops |
| `agent_cascade_stops_child_debouncers_and_spares_the_health_one` | `src/application/disconnect_agent.rs` | adapted and renamed: same |

## 9. Validation baseline

`cargo audit` was run on 2026-11-30 in this worktree. It exits 1 with
`RUSTSEC-2026-0543` ("chrono is unmaintained", no fixed upgrade) and
`warning: 1 allowed warning found`. The advisory predates the feature and is
out of scope; the gate records exit 1 and requires no new advisory. All seven
Python files named by the spec exist under `scripts/`.


`speckit validate` on the generated feature before this research exits 6 with
one error and zero warnings:
`security-requirements.missing` on
`doc/arch/sdd/009-subscription-stability-and-producer-buffers-pace-and-dirty/spec.md`.
The 5,587 `info` lines are the repository baseline and name no feature file.
Filling `## Security Requirements` and writing one scenario per FR removes the
error; the target is exit 0 with zero errors and zero warnings on the
feature's own artifacts.

## 10. Questions the plan settles

All of them are answered by `plan.md`; the decision id is given.

1. The end call is a defaulted `ProducerForwarder::forward_resource_end`
   (D-2); the seam is already installed at `prod.rs:537-539`.
2. `MemoryRegistry::end_resource` spawns a short-lived `finish_resource` that
   broadcasts, then closes lanes, then drops peers (D-2).
3. `LaneNotifierBridge::close_lanes(uri)` on the existing bridge, which
   already holds the adapter; the registry side stays weak (D-2).
4. Activity is a successful delivery or read-cursor advance; one `Weak`-held
   reaper per adapter at 250 ms (D-2).
5. The mux drain is `Weak`-held and exits on upgrade failure; an outbound
   consumer owns the receiver and exits on sender drop (D-4).
6. Per-kind arrays indexed by `ResourceKind::index()` (D-4).
7. One shared UTF-8 window helper in `application::read_resource`, applied to
   all four schemes; the resolved cap feeds the renderer; the port gains
   windowed snapshots (D-3).
8. A private `ChunkedBytes` snapshot behind `ArcSwap`; the property tests
   adapt to the accessor (D-5).
9. `ForwardRecord` gains `forward_id: Arc<str>`, set before the task moves the
   route (D-2).

## 11. Cleanup

No build ran in this phase. The worktree keeps the generated artifacts and
this research. The probe patches and logs under `/var/tmp/ssh-mcp/` stay for
the plan and the implementation.

## 12. Live probe — NFR-001 to NFR-005

Measured on 2026-11-30 on the session host, both binaries in the unoptimized
`dev` profile (`target/debug/ssh-mcp`, `target/debug/ssh-mcp-stdio`) per P-07
and `rust-test-and-release-builds.md`. The fixture is a throwaway
`/usr/sbin/sshd` on `127.0.0.1` with an ephemeral ed25519 keypair under
`/tmp/ssh-mcp-probe-009/`; `~/.ssh` is untouched (the TOFU known_hosts file
is a probe scratch file). Baseline is the `master` tip `5f10e3c` built in a
detached worktree with the same toolchain and flags; the repaired binary is
this worktree. Every command is the same on both sides.

Probe harness: `/tmp/ssh-mcp-probe-009/probe.py`. Logs:
`/tmp/ssh-mcp-probe-009-logs/` (`probe-new5.out`, `probe-base.out`,
`mini-base3.out`, `results-new5.json`, `results-base3.json`, server and sshd
logs). CPU is the `/proc/<pid>/stat` `utime + stime` delta over the window;
RSS is `/proc/<pid>/stat` `rss` pages. The baseline shell probe used a 1 MiB
pre-fill and 10,000 lines because its uncapped read did not finish inside the
20 s bound at a 12 MiB fill; the repaired shell probe used the plan's 12 MiB
pre-fill and 30,000 lines.

| NFR | Probe | Baseline `5f10e3c` | Repaired | Target | Verdict |
| --- | --- | --- | --- | --- | --- |
| NFR-001 | 5 s `dd if=/dev/zero bs=64k count=2000`, `sub_open`, 5×1 s samples | 74.2% of one core (3.71 s CPU / 5.0 s) | 16.6% (0.83 s / 5.0 s) | < 30% | pass |
| NFR-002 | 60 s of 80-byte lines (~500 lines/s), `sub_open`, filled ring, 12×5 s samples | 3.2% (1 MiB pre-fill) | 3.9% (12 MiB pre-fill) | < 10% | pass |
| NFR-002 | RSS growth over the same window | +6,628 KiB (1 MiB pre-fill) | +1,024 KiB | < 10 MiB | pass |
| NFR-003 | `sleep 1; dd bs=64k count=100`, `inline_push=true`, reconstruct `bytes_b64` | 56.1/s, 6,553,600/6,553,600 bytes | 56.7/s, 6,553,600/6,553,600 bytes | <= 500/s, complete | pass |
| NFR-004 | 60 s idle on a live command, keepalive 30 s | 14 notifications | 2 notifications | <= 2 | pass |
| NFR-004 | 60 s after the command terminal | 14 notifications | 0 notifications | 0 | pass |
| NFR-005 | one `resources/read` of the shell ring | 17,272 ms for 1,870,472 bytes (uncapped) | 58.3 ms for 65,536 bytes (capped) | < 100 ms | pass |

Notes on the numbers:

- The baseline force-flush tick broadcast every 5 s with no pending window, so
  the idle probe saw 12 empty force flushes plus 2 keepalives (14) and the
  same 14 kept firing after the terminal, because nothing stopped the task.
  The repaired binary emits only the 2 keepalives while the resource lives and
  none after the terminal; the terminal closes the lane and stops the task.
- The baseline `resources/read` returned the whole ring in one JSON-RPC line
  (1.87 MB of NUL bytes escape to ~11 MB of JSON) and the client's SSE line
  parser is quadratic on the single line; at a 12 MiB ring the read did not
  finish inside the 20 s bound. The repaired read carries 65,536 bytes by
  default.
- NFR-003 passes on both sides with this command; the 2,006/s baseline in
  `spec.md` came from a longer `dd` run on the session host. The repaired
  producer copies only new bytes, which is what NFR-001 measures directly.
- No sshd or server process from the probe is left running, and the probe
  directory is removed after the results and logs are copied to
  `/tmp/ssh-mcp-probe-009-logs/`.
