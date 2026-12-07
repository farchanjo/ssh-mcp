---
name: system-internals
description: How ssh-mcp works end to end - the domain id newtypes and status enums, the CAS lifecycle and its dead-in-production cascade, the subscription pipeline from sub_open through the debouncer to notifications, every tool-to-use-case request flow, the configuration defaults and caps, the three binaries, the error pipeline, the implemented speckit features, the recorded open issues and a glossary - with the file to read for each. Use when orienting in the codebase or tracing a request across layers.
---
# ssh-mcp system internals

Read this to orient; confirm every claim in the cited file before changing it.
Layer rules: `.claude/rules/architecture.md`. Lock-free rules:
`.claude/rules/code-quality.md`. Where docs and code disagree, the code wins
(drift list below).

## Domain model

Ids are newtypes `SessionId, CommandId, ShellId, SerialId, TransferId,
ForwardId, AgentId, PeerId` (`src/domain/ids.rs`), `RsyncId`
(`src/domain/rsync_ids.rs`) and `SubId` as UUIDv7
(`src/domain/subscription.rs`). `SessionEntity` carries an optional `agent_id`,
a health flag and a timestamp. Reuse policy is `Suggest` (default) | `Auto` |
`ForceNew` (`src/domain/policy.rs`).

Status enums: Command Running/Completed/Cancelled/Failed; Shell Open/Closed;
Transfer Running/Completed/Failed/Cancelled; Forward Running/Stopped/Failed;
Rsync Pending/Probing/Running/Completed/Failed/Cancelled in `AtomicU8`. DashMap
repos are built in `src/composition/prod.rs`; serial state lives in
`SERIAL_REGISTRY`. `ResourceKind`: Shell, Command, Transfer, Session, Forward,
Serial, Rsync (`src/ports/subscriber_registry.rs`).

## Lifecycle

ADR 0003. States Owned=0, Observed=1, Releasing=2, Closed=3; only Closed is
terminal (`src/domain/lifecycle.rs`). Default policy `release_when_no_subs:false`,
`grace_ms` `DEFAULT_GRACE_MS=5000`, `cascade_session:false`; with tool args
present the grace falls back to 2000 and cascade is hard-coded false
(`tool_router.rs`). DRIFT: `docs/ARCHITECTURE.md` says 2000 and cascade true.

CAS edges in `src/adapters/lifecycle/refcount.rs`: `promote_to_observed`
Owned|Releasing -> Observed, Closed -> `ResourceGone`; the last `on_unsubscribe`
arms Releasing only if the policy allows; `force_close` swaps to Closed; TOCTOU
compensation follows the CAS. The grace timer polls every 250 ms and CASes
Releasing -> Closed (`grace_timer.rs`).

GOTCHA: the grace timer and `force_close` change only the lifecycle state; the
shell, command or transfer keeps running. Cascade `CascadeCoordinator`
(`cascade.rs`) moves Active -> Reaped at refs == 0, but it is dead in
production (`inc_session` runs only when `cascade_session` is true, always
false; `install_auto_disconnect_hook` has no production caller). No
refcount-gated reaper exists; the only TTL is the russh inactivity timeout of
5 min.

GOTCHA: `sub_open`/`sub_close` never call `on_subscribe`/`on_unsubscribe`; only
legacy `resources/subscribe`/`unsubscribe` do.

The leak watcher warns after `SSH_SUB_LEAK_RISK_WARN_S` (2 s) and calls
`force_close` after `KILL_S` (0=off), stdio only
(`src/adapters/lifecycle/leak_watcher.rs`). Agent bulk disconnect is
`disconnect_agent.rs` (list_by_agent -> per-session cleanup ->
unregister_agent). Session disconnect `disconnect_session.rs` aborts transfers,
closes shells, cancels commands, purges the row, closes the health lane, emits
`terminal(Session)` and calls `ssh.disconnect`. The peer GC tick lives in
`src/adapters/subscription/legacy.rs`; HTTP passes `None` tables and
`PeerGcUseCase` has no caller.

## Subscription pipeline

`sub_open` (`src/application/subscription_admin.rs`): parse the URI -> guard
(shell/command/transfer/session must exist; forward/serial/rsync permissive,
`resource_guard.rs`) -> open the lane (caps 16 per URI, 1024 total) ->
`ensure_for_uri` starts the debouncer -> inline push only if the peer capability
was recorded. Pause/resume uses a `paused` AtomicBool and resume sends one
catch-up; filter hot-swaps the regex; replay sends a `Snapshot` marker with a
clamped cursor. Lane lifetimes Manual (default) | AutoClose | Lease; the reaper
runs every 250 ms.

The real delivery path (HTTP and stdio): producer pokes the legacy
`SUBSCRIPTION_REGISTRY` -> forwarder -> `MemoryRegistry` -> debouncer task
(select over flush_now, waker, force-flush tick and keepalive tick,
`memory_registry.rs`) -> broadcast (`LaneFanoutBridge` legacy window, then
legacy peers) -> client `notifications/resources/updated`. GOTCHA:
`SubscriberLaneAdapter::produce` and LagPolicy dispatch have test-only callers;
ChannelMux output goes to a discard consumer (`prod.rs`), so ADR 0004 fairness
and ADR 0006 policies do not shape what clients receive. ChannelMux
round-robins `try_recv` with `cursor_lane`, and the drain spawns on the first
`register_lane`.

LagPolicy defaults to `Snapshot`; `DropOldest` behaves as DropNewest + `Lagged`
(BUG #19); `BlockSlow` falls back to snapshot. Flushing: `record_bytes` fires
`flush_now` past 64 KiB; force-flush is silent when not dirty; keepalive is
unconditional; `flush_now` has a 10 ms cooldown.

Inline push: `record_bytes_with_tail` -> `notify_lanes_inline` when inline lanes
exist, then `record_bytes`; `compose_inline_payload` advances the lane cursor
and reserves `inline_seq` (`lane_bridge.rs`). Resource end: `finish_resource`
final-flushes, closes lanes, drops peers, stops the debouncer and removes maps;
session and rsync go through `SubscriptionEndSink`
(`src/composition/resource_end.rs`). `?cursor=auto` is tracked per (peer, uri);
the peer is keyed by `Mcp-Session-Id` or the stdio singleton (`rmcp_peer.rs`).

## Request flows

| Tool | Use case |
|---|---|
| ssh_connect | `connect_session.rs` (reuse) |
| ssh_disconnect | `disconnect_session.rs` |
| ssh_disconnect_agent | `disconnect_agent.rs` |
| ssh_exec | `execute_command.rs` (persist -> spawn -> track_resource -> poke) |
| ssh_exec_output | `get_command_output.rs` |
| ssh_exec_cancel | `cancel_command.rs` (force_close) |
| ssh_run | connect+exec+output+disconnect in `tool_router.rs` |
| ssh_shell_open | `open_shell.rs` (INITIAL_BUFFER peek ~100 ms) |
| ssh_shell_write | `write_shell.rs` |
| ssh_shell_press | `send_key.rs` |
| ssh_shell_read | `read_shell.rs` |
| ssh_shell_wait_for | `wait_for_pattern.rs` (30 s default, 5 min cap, 50 ms poll) |
| ssh_shell_close | `close_shell.rs` |
| ssh_upload / ssh_download | `upload_file.rs` / `download_file.rs` |
| ssh_transfer_progress | `get_transfer_progress.rs` (cap 10 transfers/session) |
| ssh_rsync | `rsync_sync.rs` (guard -> cap 4 -> select_transport -> feature gate -> start -> register -> spawn_progress_pump) |
| ssh_forward | `forward_port.rs` (`port_forward` feature) |
| serial_* | `tool_router.rs` straight to `SERIAL_REGISTRY` (no use case) |
| sub_* | `subscription_admin.rs` |

## Configuration

`src/adapters/config/internal/mod.rs`: debounce 1000 ms (range 5-5000),
force-flush 5000 ms, flush bytes 65536, keepalive 30 s, resource read max
64 KiB, inline coalesce 10 ms, lane buffer 1024, mux buffer 8192, subs per URI
16, subs total 1024, peer GC 30 s (5-300), inline max per notify 32 KiB, daemon
relay false. Per-session caps: commands 100 (`src/adapters/config/env.rs`),
shells 10, transfers 10, rsync 4; no max-sessions cap. HTTP bind
`MCP_HOST`/`MCP_PORT`/`MCP_HTTP_PATH`.

DRIFT: `docs/RESOURCES.md` says 200/1000 ms; `SSH_LAG_POLICY_DEFAULT`,
`SSH_BP_BLOCK_TIMEOUT_MS`, `SSH_REPLAY_WINDOW_BYTES` and
`SSH_FILTER_REGEX_MAX` have no production consumer.

## Binaries

`ssh-mcp` (`src/main.rs`, `run_http`, server per HTTP session, peer GC, no leak
watcher); `ssh-mcp-stdio` (`run_stdio`, leak watcher + peer GC); `ssh-mcp-tail`
(`daemon|run|shell`, duplex rmcp, 13 NDJSON ops, no peer GC or leak watcher -
DRIFT against `docs/ARCHITECTURE.md`).

## Errors

ADR 0007 defines seven categories with retry rules but has no category type in
code. The flow is `classify_error` -> `with_detail` -> `format_error` (DETAIL
cap 2048) -> `CallToolResult` with `is_error`; NOT_FOUND gets closest-match
suggestions.

## Implemented speckit features

001 russh advisory upgrade (russh 0.65.4 / russh-sftp 4.0.0); 002 rmcp SDK
upgrade (3.11, ceiling 2025-11-25); 003 direct dependency refresh (md-5, sha2,
base64, tower-http); 004 documentation drift corrections; 005 subscription pause
gates delivery; 006 resources-subscribe opens no lane; 007 sub_open resource
guard; 008 debouncer one task per URI stopped on last consumer; 009 lane reaper,
resource-end, ChunkedBytes, dirty gating.

## Open issues recorded in `session.md`

HTTP session replaces the process-wide forwarder of the previous session; the
grace timer/`force_close` change state only; a concurrent unsubscribe can swallow
a new subscriber; an unsubscribe racing `on_subscribe` returns Internal; the
daemon `subscribe` op drops options, `unsubscribe` sends sub_id as URI and the
ack has no sub_id; serial ports are reachable across HTTP sessions; HTTP and
forwards bind 0.0.0.0 and HTTP has no auth; `INVALID_LIFETIME`/
`INVALID_LAG_POLICY` are never emitted; frozen descriptions list codes never
emitted.

## Glossary

| Term | Meaning |
|---|---|
| Lane | Per-`SubId` delivery channel with its own buffer and cursor. |
| SubId | UUIDv7 identifier of one subscription lane. |
| Cursor | Monotonic byte offset into a resource's output. |
| Grace | `grace_ms` window before a Releasing resource closes. |
| release_when_no_subs | Policy flag that arms release on the last unsubscribe. |
| Cascade | Refcount-driven child teardown coordinated by `CascadeCoordinator`. |
| Debouncer | One task per URI coalescing pokes into notifications. |
| Poke | Producer signal that new bytes exist for a resource. |
| Force-flush | Timer that broadcasts even without a poke. |
| Keepalive | Unconditional periodic notification. |
| Flush bytes | 64 KiB threshold that forces an immediate flush. |
| Inline push | `notifications/ssh/output` delivery that skips pull-mode. |
| inline_seq | Per-lane sequence reserved for inline fragments. |
| Capability registry | Records the `ssh_inline_push` echo per peer. |
| Nonce | 8-hex token in an output block header. |
| LagPolicy | Slow-consumer strategy: Snapshot, DropOldest, BlockSlow. |
| ChannelMux | Round-robin multiplexer over lanes (test-only delivery today). |
| Resource end | Final flush, lane close and map removal for a resource. |
| Forwarder | Legacy-to-hexagonal bridge that mirrors producer events. |
| Peer GC | Periodic sweep of closed-lane peers. |
| SUB_LEAK_RISK | Warning that a subscription outlived its risk threshold. |
| Agent id | Optional grouping for sessions and bulk disconnect. |
| Reuse | Suggest, Auto or ForceNew session matching on connect. |
| Wire/Sftp | rsync transport choice; Wire needs remote protocol >= 31. |
| `_meta.idempotency_key` | Key that dedups a retried tool call. |

## Known pitfalls and drift

- `docs/ARCHITECTURE.md` claims grace 2000 and cascade true; the code says 5000
  and false.
- `docs/RESOURCES.md` claims a 200 ms debounce and 1000 ms force-flush; the
  defaults are 1000 and 5000.
- The cascade is wired but dead in production.
- `sub_open`/`sub_close` skip the lifecycle hooks.
- Grace and `force_close` do not stop the underlying work.
- ChannelMux delivery is discarded, so fairness and lag policies do not reach
  clients.
- Four `SSH_*` variables are resolved but unused.
- `ssh-mcp-tail` lacks peer GC and the leak watcher.

## Templates

| Need | Read |
|---|---|
| Session connect and reuse | `src/application/connect_session.rs` |
| Session disconnect and cascade | `src/application/disconnect_session.rs` |
| Subscription admin | `src/application/subscription_admin.rs` |
| Resource guard | `src/application/resource_guard.rs` |
| Debouncer and flush | `src/adapters/subscription/memory_registry.rs` |
| Lane bridge and inline push | `src/adapters/subscription/lane_bridge.rs` |
| Lifecycle CAS | `src/adapters/lifecycle/refcount.rs` |
| Grace timer | `src/adapters/lifecycle/grace_timer.rs` |
| Cascade | `src/adapters/lifecycle/cascade.rs` |
| Leak watcher | `src/adapters/lifecycle/leak_watcher.rs` |
| Resource end sink | `src/composition/resource_end.rs` |
| HTTP and stdio entry points | `src/main.rs`, `src/bin/ssh_mcp_stdio.rs`, `src/composition/prod.rs` |
