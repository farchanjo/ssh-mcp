---
id: 01a25387-81f8-7400-948d-58d94fb7480c
number: 012
slug: split-the-four-modules-that-mix-a-general-and-a-special
status: implemented
created_at: 2026-12-08T02:41:59.288102915Z
---
# Feature Specification: Split The Four Modules That Mix A General And A Special

Feature: 012-split-the-four-modules-that-mix-a-general-and-a-special
Created: 2026-12-08

Four modules carry a general mechanism and a specific purpose side by side, and
`module.special-general-mix` reports each of them: the leak watcher
(`src/adapters/lifecycle/leak_watcher.rs`, 767 lines), the rmcp peer
(`src/adapters/notifier/rmcp_peer.rs`, 290 lines), the SSH client
(`src/adapters/ssh/internal/client.rs`, 1,733 lines) and the subscription admin
(`src/application/subscription_admin.rs`, 2,196 lines). One of the two purposes
loses its place in each file: the alert vocabulary sits under a watcher, the
rmcp handle sits under a peer table, command I/O sits under a connection
module, and eight of nine subscription use cases sit under the subscribe one.

This is F-02 of the code-quality program
(`doc/arch/quality/code-quality-roadmap.md`) and the second recurrence item to
retire. It is a move: behavior, bytes, tool names, render text and public
contracts do not change. ADR 0014 governs the move; ADR 0015 forbids a new
lint suppression.

## Why

- The leak watcher file is named for the watcher, but half its surface is the
  `SUB_LEAK_RISK` alert vocabulary that the render layer and the integration
  probes consume. A reader looking for the alert shape has no reason to open a
  watcher.
- The rmcp peer file is named for one handle, but its first half is a generic
  `PeerId` table that the notifier and the legacy subscription bridge import.
- The SSH client file is named for a connection, but two thirds of its lines
  are command execution, PTY setup, output collection and timeout helpers.
- The subscription admin file is named for subscribe, but it hosts eight more
  use cases (unsubscribe, pause, resume, filter, replay, list, stats, daemon
  stats) with their DTOs.
- The rule is recurrent. A split now makes each purpose findable by file name
  and shortens the next feature's read.

## Behavior after the feature

1. The alert vocabulary moves to `src/adapters/lifecycle/leak_risk.rs`:
   `LeakRiskAlert`, `LeakRiskSeverity`, `LeakWatcherProbe` and
   `alert_canonical_uri`. `leak_watcher.rs` keeps the watcher, its config, its
   handle, the scan loop and `classify`.
2. The rmcp handle moves to
   `src/adapters/notifier/rmcp_peer_handle.rs`: `PeerKey`,
   `peer_key_from_context` and `RmcpPeerHandle`. `rmcp_peer.rs` keeps
   `PeerTable` and `new_peer_table` and re-aliases the handle for the existing
   `infra::mcp::peer_handle` surface.
3. Command execution leaves `src/adapters/ssh/internal/client.rs`:
   `command.rs` takes the synchronous exec, channel open, retry and collection
   helpers; `command_async.rs` takes the async exec, the collect loop, the PTY
   shell and the timeout helpers. `client.rs` keeps address parsing, client
   config, connect, auth chain and the connection retry.
4. `src/application/subscription_admin.rs` becomes a module root that declares
   `subscribe`, `unsubscribe`, `toggle`, `filter`, `replay` and `query`; each
   file carries its DTOs, its use case and its tests. `query` holds list,
   stats and daemon stats.
5. Every production import is the full `crate::` path (D-06). Tests may keep
   `super::`. No `pub use` is added; the two aliases in item 2 are type
   aliases, not re-exports.
6. No behavior, wire, error, default or rendered line changes. Every moved
   test keeps its name and its assertions.
7. `speckit validate --offline` reports zero `module.special-general-mix`
   findings and stays at zero for two consecutive runs. No previously retired
   rule regresses (`switch.type-code` stays zero). The remaining delta is the
   per-file re-count of the split (shorter files enter the scan horizon), is
   accepted, and is assigned to the later roadmap slices that own those rules.

## Invariants

- **I-1** The four findings are gone; no file in the four slices mixes the two
  purposes after the split.
- **I-2** Layer direction is unchanged (P-01, D-03): a moved type stays in its
  layer; no adapter calls another adapter.
- **I-3** No `#[allow]` or `#[expect]` is added (ADR 0015).
- **I-4** The MCP wire is byte-identical (P-04): the snapshot suites and
  `make tools-export-check` stay green with no diff.
- **I-5** Hot-path state stays lock-free (P-02): the moves change no atomic,
  `DashMap`, `ArcSwap` or channel.
- **I-6** Every moved test keeps its name; `speckit verify` stays green.

## User Stories

- As a maintainer, I want the alert vocabulary in a file named for alerts, so
  that the render layer and the probe share one obvious home.
- As a reviewer, I want the peer table and the rmcp handle in separate files,
  so that a change to one does not read as a change to the other.
- As a maintainer, I want command I/O away from connection setup, so that a
  timeout fix does not scroll past the auth chain.
- As a reviewer, I want one subscription use case per file, so that a review
  sees the DTO, the orchestration and the test of one tool.

## Out of Scope

- Renaming any type, method or test (F-05 and F-07 own names).
- One type per file beyond the purpose split (F-06 owns the rest).
- Wrapping primitives or collections (F-10).
- Any behavior fix, including the `probe_current_alerts` clone semantics.
- `constitution.maxTypeLines`, the lint tables and the MSRV.

## Functional Requirements

### FR-001 Split the leak watcher from the alert vocabulary

`LeakRiskAlert`, `LeakRiskSeverity`, `LeakWatcherProbe` and
`alert_canonical_uri` move to `src/adapters/lifecycle/leak_risk.rs`;
`leak_watcher.rs` keeps `LeakWatcher`, `LeakWatcherConfig`,
`LeakWatcherHandle`, `AlertKey`, the constants, `spawn`, `spawn_default`,
`scan_loop`, `run_scan_pass` and `classify`. `mod.rs` declares the new module.
Call sites in `composition/prod.rs`, `infra/mcp/resource_handlers.rs` and
`infra/mcp/render/connection.rs` import the new path.

**Acceptance.**
`crate::adapters::lifecycle::leak_watcher::tests::classify_returns_warn_when_owned_past_threshold`
and `crate::adapters::lifecycle::leak_risk::tests::alert_canonical_uri_emits_canonical_form`
stay green with their names; `module.special-general-mix` is gone for both
files.

### FR-002 Split the rmcp handle from the peer table

`PeerKey`, `peer_key_from_context` and `RmcpPeerHandle` move to
`src/adapters/notifier/rmcp_peer_handle.rs`; `rmcp_peer.rs` keeps `PeerTable`
and `new_peer_table`. `rmcp_peer.rs` carries `pub type RmcpPeerHandle =
crate::adapters::notifier::rmcp_peer_handle::RmcpPeerHandle;` so
`infra::mcp::peer_handle` keeps its surface. `rmcp_adapter.rs` and
`composition/prod.rs` import the new path.

**Acceptance.**
`crate::adapters::notifier::rmcp_peer::tests::new_peer_table_starts_empty` and
`crate::adapters::notifier::rmcp_peer::tests::drop_by_id_clears_both_maps`
stay green; the handle's dyn-safety assertion stays green in its new module.

### FR-003 Split command execution from connection setup

Synchronous exec, channel open, retry and collection move to
`src/adapters/ssh/internal/command.rs`; async exec, the collect loop, the PTY
shell and the timeout helpers move to
`src/adapters/ssh/internal/command_async.rs`. `client.rs` keeps
`build_client_config`, `parse_address`, `connect_to_ssh_with_retry`,
`build_backoff`, `execute_with_retry`, `interpret_retry_result`,
`connect_to_ssh`, `DEFAULT_KEY_NAMES`, `discover_default_keys` and
`build_auth_chain`. `internal/mod.rs` declares both modules; `russh_adapter.rs`
and `sftp/internal/sftp.rs` import the new paths.

**Acceptance.**
`crate::adapters::ssh::internal::command::tests::deadline_covers_channel_open_and_exec`
and `crate::adapters::ssh::internal::client::tests::address_parsing::test_host_with_port`
stay green; the terminal tests keep their names under `command_async`.

### FR-004 Split the subscription use cases by purpose

`subscription_admin.rs` becomes a module root declaring `subscribe`,
`unsubscribe`, `toggle`, `filter`, `replay` and `query`. Each file carries its
request/outcome DTOs, its use case and its tests; `query` carries `ListSubs*`,
`SubStats*`, `DaemonStats*` and `summary_kind_str`. `composition/mod.rs`,
`composition/prod.rs`, `infra/mcp/tool_router.rs` and
`infra/mcp/render/subscription.rs` import the new paths.

**Acceptance.**
`crate::application::subscription_admin::subscribe::tests::subscribe_returns_sub_id_and_canonical_uri`
and `crate::application::subscription_admin::query::tests::daemon_stats_aggregates_lane_counters`
stay green; every moved test keeps its name and assertions.

### FR-005 No behavior or wire change and no new suppression

The four slices keep every other test green. No tool name, argument, response
line, structured key, status value, resource URI, error code or default moves.
No `#[allow]`/`#[expect]` is added. `make tools-export-check` exits 0 with no
diff.

**Acceptance.**
`crate::infra::mcp::render::connection::tests::disconnect_render_emits_block`
and `crate::infra::mcp::render::connection::tests::list_sessions_render_appends_warn_line_for_each_alert`
stay green; `make gates` is green.

### FR-006 The recurrence item retires

`speckit validate --offline` reports zero `module.special-general-mix`
findings on two consecutive runs. No previously retired rule regresses
(`switch.type-code` stays zero). The total moves from 6,235 to 6,272 because
the split files enter the scan horizon; that delta is accepted and assigned
to the later roadmap slices that own each rule. `speckit missing --offline`
drops the item after the 50-run window rolls past the last firing run.

**Acceptance.**
`cargo fmt --all -- --check`, `cargo check --all-features --all-targets`,
`cargo clippy --all-features -- -D warnings`,
`cargo nextest run --lib` and
`cargo nextest run --tests --features test-fixtures` exit 0.
`crate::adapters::lifecycle::leak_risk::tests::leak_risk_alert_eq_is_field_wise`
is the sync proof that binds the scenario.

## Security Requirements

- **Data sensitivity/classification.** No new data class. The moved types are
  the leak alert (resource kind, id, age, severity), the peer id table and the
  command buffers; none is secret.
- **Authentication/authorization.** The SSH auth chain stays in `client.rs`
  with the same order (password, key, agent). The split moves no credential
  and changes no authorization check.
- **Input validation.** Unchanged. The URI parser, the address parser and the
  filter regex live where they lived; only the module path moves.
- **Cryptography in transit/at rest.** Untouched. No key material crosses a
  new boundary.
- **Logging/audit.** The log call sites move with their function; the text is
  unchanged. No new log line.
- **Error-handling information exposure.** The error variants and their
  `DETAIL` mapping move as they are; no message is reworded.

## Acceptance Scenarios

Given the alert vocabulary and the watcher
When  the split lands
Then  the alert types live in `leak_risk.rs` and the watcher in
      `leak_watcher.rs` (FR-001).

Given the peer table and the rmcp handle
When  the split lands
Then  the table stays in `rmcp_peer.rs` and the handle moves to
      `rmcp_peer_handle.rs` (FR-002).

Given connection setup and command execution
When  the split lands
Then  the connection stays in `client.rs` and command I/O moves to
      `command.rs` and `command_async.rs` (FR-003).

Given the nine subscription use cases
When  the split lands
Then  each purpose file carries its DTOs, use case and tests (FR-004).

Given the finished tree
When  the gate and the catalogue check run
Then  both are green and the wire is unchanged (FR-005).

Given the finished tree
When  validate runs twice
Then  the rule is zero on both runs and no other rule rose (FR-006).

## Edge Cases

- A moved test keeps its name; a test path in a doc comment is updated in the
  same commit.
- `PeerTable` stays reachable through `rmcp_peer::PeerTable`; the
  `infra::mcp::peer_handle` alias keeps compiling.
- `russh_adapter.rs` imports both `client` and the command modules; the
  compiler names a missed import.
- The subscription test module is large; it splits with its use case, not by
  line count.
- `summary_kind_str` is `pub` (pre-existing) and moves with `query`; its
  visibility does not change.

## Observability

No metric, span or log line is added or removed. The moved functions keep
their `tracing` call sites.

## Crew

- agent: spec-lead
  skills: ssh-mcp-dev, system-internals, protocols
- agent: implement-lead
  skills: ssh-mcp-dev, rust-lints, rust-idioms, tokio-concurrency, testing, ssh-transport, mcp-server, system-internals

## Clarifications

Answered on 2026-12-08 from the feature worktree and the cited lines.

### Q-1 Why is `PeerTable` kept in `rmcp_peer.rs`?

`infra` may import `adapters::notifier::rmcp_peer` only
(`.claude/rules/architecture.md:37`). The table is the type `infra` reaches
through `infra::mcp::peer_handle`; keeping it in `rmcp_peer` and aliasing the
handle keeps the layer allow-list intact.

### Q-2 Why a type alias and not `pub use`?

`clippy::pub_use` is denied (ADR 0014). A type alias is not a re-export and
keeps `RmcpPeerHandle::resolve` callable.

### Q-3 Does the subscription split go one file per use case?

No. F-06 owns one-type-per-file. This feature groups by purpose; `query`
holds three read-only use cases, and the rest are one per file.

### Q-4 Are test modules split too?

Yes, with their use case. A test keeps its name; only its module path changes.
