# Implementation Plan: Split The Four Modules That Mix A General And A Special

## Overview

Four purpose splits, four commits, one rule. Each module keeps its general
mechanism and the specific purpose moves to a file named after it. No behavior
fix, no rename, no wire change. ADR 0017 records the boundary; ADR 0014 is the
move convention; ADR 0015 forbids a new suppression.

The work is confined to the four modules, their `mod.rs`, the import sites the
compiler names, and the corpus. `research.md` is not created: the boundaries
are read in place and are cited below.

## Technical Approach

### 1. Leak watcher (FR-001, I-1, I-3)

New `src/adapters/lifecycle/leak_risk.rs` takes, in this order:
`LeakRiskAlert` (`leak_watcher.rs:60`), `LeakRiskSeverity` (`:74`),
`LeakWatcherProbe` (`:113`) and `alert_canonical_uri` (`:218`), with their doc
comments and the `AlertKey`? No: `AlertKey` (`:106`) stays with the watcher
map. `leak_watcher.rs` keeps the constants, `LeakWatcherConfig`, `LeakWatcher`,
`LeakWatcherHandle`, `spawn`, `spawn_default`, `scan_loop`, `run_scan_pass`,
`classify` and the probe impl.

`leak_watcher.rs` imports the moved items by full path:
`use crate::adapters::lifecycle::leak_risk::{LeakRiskAlert, LeakRiskSeverity,
LeakWatcherProbe, alert_canonical_uri};`. `mod.rs` adds `pub mod leak_risk;`
alphabetically before `leak_watcher`.

Import sites to update: `src/composition/prod.rs:46`,
`src/infra/mcp/resource_handlers.rs:30` and `:1051`,
`src/infra/mcp/render/connection.rs:15`. Each becomes
`crate::adapters::lifecycle::leak_risk::{...}` for the moved names; the
watcher names stay `leak_watcher`.

Tests: `alert_canonical_uri_emits_canonical_form` (`:711`),
`leak_risk_alert_eq_is_field_wise` (`:560`) and the alert builders used by
them move to `leak_risk.rs`. `classify_*`, the config tests, the watcher
integration tests and the probe tests stay in `leak_watcher.rs`. Names do not
change.

### 2. rmcp peer (FR-002, I-1, I-2)

New `src/adapters/notifier/rmcp_peer_handle.rs` takes `PeerKey` (`:48`),
`peer_key_from_context` (`:63`) and `RmcpPeerHandle` (`:194`) with its `impl`
(`:203`) and `impl PeerHandle` (`:227`). `rmcp_peer.rs` keeps `PeerTable`,
`new_peer_table` and `use crate::adapters::notifier::rmcp_peer_handle::PeerKey;`.

`rmcp_peer.rs` adds `pub type RmcpPeerHandle =
crate::adapters::notifier::rmcp_peer_handle::RmcpPeerHandle;` and
`pub type PeerKey = crate::adapters::notifier::rmcp_peer_handle::PeerKey;`
after the `PeerTable` impl. The `infra::mcp::peer_handle` aliases
(`src/infra/mcp/peer_handle.rs:41`, `:44`) keep compiling unchanged.
`rmcp_adapter.rs` and `composition/prod.rs` keep `PeerTable` from
`rmcp_peer`; their doc links to `RmcpPeerHandle` update to the new module.

Tests: `_assert_peer_handle_dyn_safe` (`:247`) moves with the handle;
`new_peer_table_starts_empty` (`:252`), `peer_key_eq_and_hash_distinguishes_variants`
(`:264`) and `drop_by_id_clears_both_maps` (`:276`) stay. A test that imports
`PeerKey` through `super::` changes to `crate::adapters::notifier::rmcp_peer_handle::PeerKey`
where the module moved.

### 3. SSH client (FR-003, I-1, I-3, I-5)

New `src/adapters/ssh/internal/command.rs` takes the synchronous path:
`execute_ssh_command` (`client.rs:450`), `collect_response` (`:472`),
`open_channel_under_deadline` (`:507`), `bounded_open` (`:525`),
`open_and_exec_command` (`:545`), `open_session_with_retry` (`:568`),
`open_backoff_ms` (`:591`), `collect_sync_output` (`:603`) and the `tests`
submodules `deadline*`, `transient_open_errors`.

New `src/adapters/ssh/internal/command_async.rs` takes the async path:
`execute_ssh_command_async` (`:653`), `open_async_channel` (`:680`),
`finish_open_channel` (`:709`), `handle_open_error` (`:716`),
`is_transient_open_error` (`:743`), `wait_with_cancel` (`:755`),
`exec_async_command` (`:769`), `CollectStop` (`:784`),
`run_with_cancellation_and_timeout` (`:799`), `handle_cancellation` (`:830`),
`handle_timeout` (`:855`), `timeout_step` (`:873`), `open_pty_shell` (`:911`),
`execute_ssh_command_async_pty` (`:948`), `request_pty_on_channel` (`:972`),
`collect_async_output` (`:997`), `CollectBuffers` (`:1021`),
`run_collect_loop` (`:1032`), `process_channel_msg` (`:1068`),
`publish_stdout` (`:1103`), `publish_stderr` (`:1137`),
`flush_local_buffers` (`:1168`), `broadcast_close` (`:1192`) and the
`terminal` test submodule (`:1552`).

`client.rs` keeps `build_client_config` (`:91`), `parse_address` (`:152`),
`connect_to_ssh_with_retry` (`:198`), `build_backoff` (`:237`),
`execute_with_retry` (`:250`), `interpret_retry_result` (`:292`),
`connect_to_ssh` (`:330`), `DEFAULT_KEY_NAMES` (`:368`),
`discover_default_keys` (`:380`) and `build_auth_chain` (`:401`), with the
`address_parsing`, `client_config`, `retry_delay_constant`,
`default_key_discovery` and `auth_chain_building` test submodules.

`internal/mod.rs` adds `pub(crate) mod command;` and
`pub(crate) mod command_async;`. `russh_adapter.rs:76` and
`sftp/internal/sftp.rs:38` import the moved functions from the new modules.
Shared constants `FLUSH_THRESHOLD` (`:986`) move to `command_async.rs`; the
`MAX_ATTEMPTS`/`BASE_BACKOFF_MS`/`MAX_BACKOFF_MS` locals stay in their
functions.

### 4. Subscription admin (FR-004, I-1, I-6)

`subscription_admin.rs` becomes a module root:

```rust
//! Subscription-administration use cases, grouped by purpose.
pub mod filter;
pub mod query;
pub mod replay;
pub mod subscribe;
pub mod toggle;
pub mod unsubscribe;
```

Moves: `subscribe.rs` = `SubscribeRequest` (`:37`), `SubscribeOutcome` (`:59`),
`SubscribeUseCase` (`:82`), `grace_ms_from` (`:206`), `lane_policy_from`
(`:216`); `unsubscribe.rs` = `UnsubscribeRequest` (`:232`),
`UnsubscribeOutcome` (`:239`), `UnsubscribeUseCase` (`:255`); `toggle.rs` =
`SubToggleRequest` (`:302`), `SubToggleOutcome` (`:309`), `PauseSubUseCase`
(`:318`), `ResumeSubUseCase` (`:345`); `filter.rs` = `SetFilterRequest`
(`:379`), `SetFilterOutcome` (`:388`), `SetFilterUseCase` (`:397`);
`replay.rs` = `ReplayRequest` (`:432`), `ReplayOutcome` (`:441`),
`ReplaySubUseCase` (`:450`); `query.rs` = `ListSubsRequest` (`:481`),
`ListSubsOutcome` (`:491`), `ListSubsUseCase` (`:498`), `SubStatsRequest`
(`:535`), `SubStatsOutcome` (`:542`), `SubStatsUseCase` (`:556`),
`DaemonStatsOutcome` (`:593`), `DaemonStatsUseCase` (`:610`),
`summary_kind_str` (`:661`).

The test module splits with its use case: `subscribe_*`, the guard tests and
the inline-push tests go to `subscribe.rs`; `unsubscribe_*` to
`unsubscribe.rs`; `pause_*`/`resume_*` to `toggle.rs`; `set_filter_*` to
`filter.rs`; `replay_*` to `replay.rs`; `list_subs_*`, `sub_stats_*`,
`daemon_stats_*` and `summary_kind_str_*` to `query.rs`. Shared test helpers
(`RecordingLaneBridge`, `lane_admin`, `PhaseFivePeer`, `RecordingActivator`,
`repos`, `guarded`, `req`) move to the file whose tests use them; `query`
keeps `lane_admin` and `repos`.

Import sites: `composition/mod.rs:55`, `composition/prod.rs:91`,
`infra/mcp/tool_router.rs:66`, `infra/mcp/render/subscription.rs:16` and the
test-only sites at `tool_router.rs:5300`, `:5319`, `:5408` and
`render/subscription.rs:533`. Each becomes the full submodule path.

### 5. Gate and retirement (FR-005, FR-006)

After the four commits: `make check`, `make fmt`, `make lint-dev`,
`make gates`, `make dev && make tools-export-check`, the four snapshot
suites, and `speckit validate --offline` twice. The rule must be zero on both
runs and no previously retired rule may regress (`switch.type-code` stays
zero). The total moves from 6,235 to 6,272; the delta is the per-file
re-count of the split, accepted and assigned to the later roadmap slices that
own those rules. `speckit missing --offline` drops the item after the 50-run
window.

## Decisions

### D-1 General file keeps its name

The mechanism is the larger, stable surface; the specific purpose is the
smaller, findable half. This matches ADR 0014 and avoids a rename in the same
change.

### D-2 `PeerTable` stays in `rmcp_peer`

`infra` may import `adapters::notifier::rmcp_peer` only
(`.claude/rules/architecture.md:37`). A type alias keeps the handle reachable
without a `pub use` and without a layer-table edit.

### D-3 Test moves keep names

A test keeps its function name; only its module path changes. The Gherkin
citation and the acceptance path move with it.

### D-4 No behavior fix rides along

`probe_current_alerts`, the `else` arms and the `get_*` names stay for their
own features.

### D-5 Four commits

One per file slice, each with its tests and its gate. The order is watcher,
peer, client, subscription: smallest blast radius first.

## File Map

| File | Requirement |
| --- | --- |
| `src/adapters/lifecycle/leak_risk.rs` (new) | FR-001 |
| `src/adapters/lifecycle/leak_watcher.rs`, `lifecycle/mod.rs` | FR-001 |
| `src/adapters/notifier/rmcp_peer_handle.rs` (new) | FR-002 |
| `src/adapters/notifier/rmcp_peer.rs`, `notifier/mod.rs` | FR-002 |
| `src/adapters/ssh/internal/command.rs` (new) | FR-003 |
| `src/adapters/ssh/internal/command_async.rs` (new) | FR-003 |
| `src/adapters/ssh/internal/client.rs`, `internal/mod.rs`, `russh_adapter.rs`, `sftp/internal/sftp.rs` | FR-003 |
| `src/application/subscription_admin.rs` and its six submodules | FR-004 |
| `src/composition/mod.rs`, `composition/prod.rs`, `infra/mcp/tool_router.rs`, `infra/mcp/render/subscription.rs`, `infra/mcp/resource_handlers.rs`, `infra/mcp/render/connection.rs` | FR-001, FR-002, FR-004 |
| `doc/arch/adr/0017-...md`, `doc/arch/sdd/012-.../`, the feature file | FR-005, FR-006 |
| `doc/arch/speckit.toml` | `Dockerfile` guard scope (carried from the owner's ops change) |
| `doc/arch/adr/0001-russh-advisory-upgrade.md` | review marker and note (review-due resolution, rides in this commit) |

## Verification Plan

Per commit, in the dev profile, `CARGO_BUILD_JOBS=4`:

1. `make check`
2. `make fmt`
3. `make lint-dev`
4. `cargo nextest run --lib <slice filter>`
5. `make gates`
6. `speckit validate --offline`

After the last commit: `make dev && make tools-export-check`, the four
snapshot suites, and two `speckit validate --offline` runs. Navigation uses
`documentSymbol` on each file before the move and `findReferences` on every
moved type and function.

No release build, no install, no signing (P-07). No dependency moves.

## Constitution

- **P-01** — moved types stay in their layer; no adapter calls another
  adapter.
- **P-02** — no atomic, `DashMap`, `ArcSwap` or channel shape changes.
- **P-03** — no `unwrap`/`expect`/`panic!` is added.
- **P-04** — the wire is byte-identical; snapshots and catalogue stay green.
- **P-05** — no tool, argument or default changes.
- **P-06** — `make gates` is the definition of done per commit.
- **P-08** — ADR 0017 records the boundary before the code.
- **P-09** — names and documents are en-US.
- **D-02** — the artifact is fixed; no suppression.
- **D-03** — the layer direction is unchanged.
- **D-06** — production imports use full `crate::` paths.
- **D-12** — four small commits, one purpose each.

## Rollback

Revert the four commits. Each is a file move and its imports; no data
migration, no configuration key, no wire change.

## Open Decisions

The three questions of ADR 0017 are settled before the code: the handle
alias, the `query` grouping and the PTY home. None blocks the plan.
