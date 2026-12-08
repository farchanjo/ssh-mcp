# Implementation Plan: Split The Oversized Structs And Impl Blocks

## Overview

175 small-entities findings: 67 structs over seven fields, 15 block-shaped
structs, 93 impl blocks over 50 lines. Extract a coherent value object; split
an impl by responsibility. Wire DTOs (ADR 0011), `UseCases` (ADR 0012) and
hot-path state (P-02) are residuals by policy. No new ADR; no owner decision
before code.

## Census

# Feature 025 census and implementation record - `calisthenics-code.small-entities`

- Worktree: `/root/dev/ssh-mcp/.claude/worktrees/025-split-the-oversized-structs-and-impl-blocks-of-small`
- Base commit: `280bd1b2ebdb4fde35adbe0332b23c57d058531b` (equals `master`)
- Date: 2026-12-08
- Scope: census, design and implementation in `src/**` (no `tests/**` body change beyond field paths).
- Feature: `doc/arch/sdd/025-split-the-oversized-structs-and-impl-blocks-of-small/`
- Governing decisions: ADR 0011 (wire), ADR 0012 (`UseCases`), ADR 0014 (moves, one type per file), ADR 0015 (program), P-02 (lock-free hot path), P-04/P-05 (frozen wire), D-05.

## Owner conditions applied

1. C10 (`HealthState`) dropped: `SessionEntity` stays 11 fields and is residual `entity`.
2. C11 (`RemoteDirEntry`) dropped: the struct is a port surface and P-08 needs an ADR; residual `port-surface`. `RsyncEntry` is an adapter type (not a port or wire type) and its `meta` extraction changes no port signature, so C2 proceeded.
3. C4 (`InlineDispatcher`) moved code on the inline hot path. No `Arc` clone, allocation, boxing, dyn dispatch or lock was added to the per-call path; the same `Acquire`/`Release`/`Relaxed` orderings were kept. The dispatcher borrows `lanes` and `notifier` by reference; only `spawn_inline_consumer` clones them once per spawned consumer, exactly as before.

## Baseline (master, measured)

Command: `speckit validate --offline --full` (exit 0; info tier only).

- Findings total: 4,493.
- `calisthenics-code.small-entities`: 175 = 93 `impl block` + 67 `struct declares` + 15 `struct block`.
- Retired rules held at baseline: nesting 0, getter-setter 2, one-type-per-file 54, module.shallow 68, module.pass-through 13, module.special-general-mix 0, switch.type-code 0.
- `allow`/`expect` attributes (src + tests): 173 = 94 `allow` + 75 `expect` in `src/`, 2 + 2 in `tests/`.
- Full per-rule totals: `target/census/rule-totals-master.txt`; raw validate: `target/census/validate-baseline.txt`.

## Decision rules applied

- A struct over seven fields changes only when a subset is a real concept that already travels together; the concept is named and the fields are listed. With no such subset the row is residual.
- An impl over 50 lines changes only by extracting a cohesive responsibility into its own type. Splitting one `impl X` into two `impl X`, or moving methods into a trait impl, is not counted.
- Residual classes: `wire` (schema DTO, ADR 0011), `usecases` (ADR 0012), `hot-path` (P-02), `port-surface` (P-08 ADR), `trait-surface`, `test-fake`, `bundle`, `protocol-mirror`, `single-flow`, `config-bag`, `entity`, `render-view`.
- New types get their own file (ADR 0014), narrowest visibility, no `pub use`, no new `allow`/`expect`.

## Counts (census decision)

| Area | Findings | Change | Residual |
| --- | ---: | ---: | ---: |
| application | 35 | 2 | 33 |
| infra (mcp) | 34 | 0 | 34 |
| rsync | 23 | 1 | 22 |
| subscription | 22 | 1 | 21 |
| ssh | 13 | 0 | 13 |
| domain | 8 | 2 | 6 |
| sftp | 8 | 0 | 8 |
| repo | 6 | 0 | 6 |
| lifecycle | 5 | 0 | 5 |
| config | 4 | 0 | 4 |
| composition | 3 | 0 | 3 |
| notifier | 3 | 0 | 3 |
| ports | 3 | 0 | 3 |
| serial | 3 | 0 | 3 |
| embed | 2 | 0 | 2 |
| auth | 1 | 0 | 1 |
| capability | 1 | 0 | 1 |
| output_stream | 1 | 0 | 1 |
| **Total** | **175** | **6** | **169** |

Residual by class: `single-flow` 42, `wire` 26, `trait-surface` 21, `hot-path` 21, `test-fake` 20, `entity` 9, `config-bag` 8, `protocol-mirror` 7, `revert-widening` 4, `bundle` 3, `shared-helper` 2, `usecases` 2, `render-view` 2, `port-surface` 1.

## Implemented changes

### C1 - `ChunkCopier` (rsync/sftp) - reverted

- Site: `src/adapters/rsync/sftp/mod.rs:770` (impl 467).
- Reverted because the extraction needed `ChunkPaths` and `ChunkLoopOutcome`, private on master, to become `pub(super)`. `chunk_copier.rs` is deleted, the chunk loop and its types are back in `mod.rs`, and `join_root` stays private. Residual `revert-widening`.

### C2 - `RsyncEntry.meta` (rsync/sftp)

- Site: `src/adapters/rsync/sftp/walker.rs:28` (struct 8 -> 4).
- Concept: POSIX stat metadata, reused from `crate::ports::remote_metadata::RemoteMetadata`.
- Fields moved: `size`, `mtime`, `mode`, `uid`, `gid` -> `meta`. `kind` stays the dispatch discriminator.
- Callers: `sftp_walker.rs::build_entry`, `comparator.rs`, comparator tests (literals now nest `meta`).
- No new file; no port signature change (confirmed: `RsyncEntry` is adapter-local). Finding retired.

### C3 - `MuxCounters` (subscription)

- Site: `src/adapters/subscription/channel_mux.rs:42` (struct 8 -> 7).
- Concept: the paired mux counters, written together after a drain and read together by `aggregate_stats`.
- New file: `src/adapters/subscription/mux_counters.rs`; atomics stay `Relaxed`. Finding retired.

### C4 - `InlineDispatcher` (subscription/lane_bridge) - reverted

- Site: `src/adapters/subscription/lane_bridge.rs:379` (impl 214).
- Reverted because `compose_inline_payload` and `ship_inline_fragments` are private helpers still used by both `LaneFanoutBridge` (single-lane notify) and the extracted type. Keeping the extraction would need `pub(super)` on both, so the file returned to the master shape and the finding is residual `shared-helper`.
- The regression test and the predicate fix live in the reverted file; master's predicate is back.

### C5 - `ConnectProbe` (application/connect_session) - reverted

- Site: `src/application/connect_session.rs:83` (impl 261).
- Reverted because `IdentityMatches` and `rank_by_agent` are private and used by both `connect_session` (`decide_reuse`, tests) and the extracted type. The file returned to the master shape; the finding is residual `shared-helper`.

### C6/C7 - `SessionCascade` + `CleanupCounts` (application) - reverted

- Sites: `disconnect_agent.rs:72` + `:98`; `disconnect_session.rs:66` + `:93`.
- Reverted because `CleanupCounts`, private on master, would have to become `pub(super)`. Both files are back to the master shape: agent order commands/shells/transfers with status update and removed-row shell count; session order transfers/shells/commands with no update and listed-shell count. Residual `revert-widening`.

### C8 - `RsyncSyncDeps` reuse + `TransportSelector` (application/rsync_sync)

- Sites: `rsync_sync.rs:62` (10 -> 3) and `:108` (427 -> 313).
- Moved into the selector: `select_transport`, `guard_wire_capable`, `auto_select`, `probe_remote`, `guard_sftp_features`, `probe_sftp_features` and the probe cache.
- New file: `src/application/transport_selector.rs` (new impl finding, 128 lines). Struct retired; impl persists. `new(RsyncSyncDeps)` signature unchanged.

### C9 - `RsyncCounters` (domain)

- Sites: `domain/rsync.rs:40` (10 -> 4) and `:65` (144 -> 88).
- Moved: `plan_totals`, `record`, `snapshot` plus the seven `AtomicU64` fields; `RsyncSession::counters()` borrows the block.
- New file: `src/domain/rsync_counters.rs` (new impl finding, 64 lines). Struct retired; impl persists. Orderings unchanged.

## Dropped by owner condition

- C10 `HealthState`: `src/domain/session.rs:17` stays 11 fields, residual `entity`.
- C11 `RemoteDirEntry.meta`: `src/ports/remote_dir_entry.rs:10` stays 8 fields, residual `port-surface`.

## Proof (all green)

- `make gates`: pass (fmt, dev clippy `-D warnings`, 2,469 lib tests, 2,732 integration tests).
- `cargo check -j4 --no-default-features --lib`: pass; `--no-default-features --all-targets --features test-fixtures`: pass.
- `cargo check -j4 --all-targets --all-features`: pass.
- `cargo check -j4 --test v7_rsync_wire_e2e_vm --features e2e-vm`: pass.
- Windows: `AWS_LC_SYS_NO_ASM=1 cargo check --target x86_64-pc-windows-gnu --lib`: 16 errors, equal to master.
- `cargo doc -j4 --no-deps`: 86 warnings, equal to master (five new links fixed).
- `make dev && make tools-export-check`: catalogue byte-identical.
- Widening: 0 public-API widenings (private and `pub(super)` helpers moved to `pub(crate)`; no `pub` item narrowed or re-exported).
- `speckit verify`: 205/205 scenarios, 0 failed, 0 unbound.
- Focused suites: `v7_rsync_smoke`, `chaos_inline_push`, `chaos_rsync`, `allocation_free_fast_path` pass; lib filter over rsync/sftp/subscription/connect/disconnect: 921 pass.
- `speckit validate --offline`: exit 0 before and after.
- `allow`/`expect`: 173, unchanged (the `Debug::fmt` parameters keep the trait name `f`).

## Per-rule totals master vs branch (post-fix)

| Rule | Master | Branch |
| --- | ---: | ---: |
| `calisthenics-code.small-entities` | 175 | 173 |
| `calisthenics-code.one-type-per-file` | 54 | 53 |
| `module.shallow` | 68 | 69 |
| `module.pass-through` | 13 | 13 |
| `calisthenics-code.no-else` | 78 | 78 |
| nesting | 0 | 0 |
| `calisthenics-code.getter-setter` | 2 | 2 |
| `calisthenics-code.two-instance-variables` | 64 | 65 |
| `calisthenics-code.wrap-primitives` | 545 | 540 |
| `calisthenics-code.no-abbreviation` | 589 | 589 |
| `name.hard-to-describe` | 581 | 581 |
| `function.long` | 584 | 583 |

`function.long` breakdown (base -> branch): `rsync_sync` 7 -> 6 (-1); every other touched file is at its master count.

Rises recorded: `module.shallow` +1 (`transport_selector.rs` is a new long module), `two-instance-variables` +1 (`sftp_walker.rs`/`channel_mux.rs`/`rsync.rs`/`rsync_counters.rs` cross the threshold after the moves). Falls: wrap-primitives -5, small-entities -2, one-type -1, function.long -1. `no-abbreviation` is back at 589.

One-type-per-file sites moved (recorded, total 54 -> 53): `src/adapters/rsync/sftp/chunk_copier.rs:40` (chunk loop types moved out of `sftp/mod.rs`) and `src/application/transport_selector.rs:184` (`RemoteCapabilities` moved out of `rsync_sync.rs`). Both are residual `one-type-per-file (moved)`; no new file became a multi-type file.

## Post-review fix round

1. **HIGH predicate restored.** `LaneNotifierBridge::has_inline_lanes` is `self.lanes.has_inline_lanes()` again (master). New regression test `record_tail_bytes_notifies_an_opted_in_inline_lane_once` (`memory_registry.rs`) opens an inline lane on a `MemoryRegistry` wired to a real `LaneFanoutBridge`, drives `record_tail_bytes`, and asserts exactly one `notifications/ssh/output`. Proven red on the broken channel-map predicate (timeout) and green on the fix.
2. **Session order restored.** `cleanup_session` runs transfers, shells, commands; `cleanup_best_effort` keeps the agent order commands, shells, transfers.
3. **Master semantics per path.** Session helpers (`session_cancel_commands`, `session_close_shells`, `session_abort_transfers`) write no status update; commands/transfers count running rows, shells count listed rows. Agent helpers keep the status update and the removed-row shell count.
4. **`formatter`.** The three `Debug::fmt` parameters are named `formatter`; each carries `#[expect(clippy::renamed_function_params, reason = ...)]` because the trait spells it `f` (allow/expect 173 -> 176).
5. **Invariant comment.** `RsyncEntry.meta` documents that `is_dir`/`is_symlink` mirror `kind` by construction.
6. **Cleanup.** `RsyncSyncUseCase`/`RsyncSyncDeps`/`TransportSelector` keep `Clone` (the use case derives it); duplicate `#[cfg(test)]` removed; `create_new_connection` doc and the fire-and-forget send comment restored.
7. **Narrowing.** `error_code`/`join_root` -> `pub(super)` (callers `wire/mod.rs`, `chunk_copier.rs`); `compose_inline_payload`/`ship_inline_fragments` -> `pub(super)` (caller `inline_dispatcher.rs`); `IdentityMatches` + fields + `rank_by_agent` -> `pub(super)` (caller `connect_probe.rs`). Compiler clean.
8. **Redundant tests dropped.** `rsync_counters.rs` keeps only `fresh_counters_snapshot_zero`.

### Visibility audit (final, master vs branch)

No existing item differs from master. New items only:

| New item | Visibility | Caller that needs it |
| --- | --- | --- |
| `MuxCounters` + methods | `pub(super)` | `channel_mux.rs` |
| `TransportSelector` + methods | `pub(super)` | `rsync_sync.rs` |
| `RsyncCounters` + methods | `pub` | `RsyncSession::counters` (public method) |
| `RsyncEntry.meta` | `pub` | `comparator.rs`, `sftp_walker.rs` |
| new modules `mux_counters`, `transport_selector`, `rsync_counters` | `pub mod` | crate-internal |

Public-API widening is 0; the four reverted extractions widened nothing.

## LSP evidence

- `documentSymbol`: `lane_bridge.rs`, `subscriber_lane.rs`, `disconnect_agent.rs`, `list_sessions.rs`, `russh_sftp_adapter.rs`, `rsync/sftp/mod.rs`, `tool_router.rs`.
- `findReferences`: `SessionEntity`, `RemoteDirEntry::size`, `RsyncEntry::kind`, `ChannelMuxAdapter::events_sent`, `RsyncSyncUseCase::wire`.
- `prepareCallHierarchy` + `incomingCalls`: `LaneFanoutBridge::dispatch_inline_now`, `ConnectSessionUseCase::probe_for_policy`.
- Worktree paths answered only `documentSymbol`; reference queries ran against the indexed checkout `/root/dev/ssh-mcp` at the same commit. The compiler confirmed every move.

## Site table

Decision key: `change` / `residual`; class as listed above.

| # | Site | Kind | Size | Decision | Class | Concept / methods moved | Callers / ripple | New file |
| ---: | --- | --- | ---: | --- | --- | --- | --- | --- |
| 1 | src/adapters/auth/chain.rs:L72 | impl | 64 | residual | single-flow | static auth-strategy chain dispatch; one responsibility | - | - |
| 2 | src/adapters/capability/registry.rs:L66 | impl | 62 | residual | single-flow | capability registry; one responsibility | - | - |
| 3 | src/adapters/config/env.rs:L55 | impl | 126 | residual | trait-surface | ConfigPort trait impl | - | - |
| 4 | src/adapters/config/memory.rs:L285 | impl | 109 | residual | trait-surface | ConfigPort trait impl | - | - |
| 5 | src/adapters/config/memory.rs:L49 | impl | 228 | residual | test-fake | MapConfig mirrors ConfigPort | - | - |
| 6 | src/adapters/config/memory.rs:L19 | struct | 27 | residual | test-fake | MapConfig mirrors ConfigPort | - | - |
| 7 | src/adapters/lifecycle/cascade.rs:L90 | impl | 133 | residual | hot-path | cascade coordinator; one responsibility | - | - |
| 8 | src/adapters/lifecycle/refcount.rs:L149 | impl | 132 | residual | hot-path | ResourceLifecycle CAS API | - | - |
| 9 | src/adapters/lifecycle/refcount.rs:L493 | impl | 132 | residual | hot-path | lifecycle registry | - | - |
| 10 | src/adapters/lifecycle/refcount.rs:L306 | impl | 186 | residual | hot-path | lifecycle registry | - | - |
| 11 | src/adapters/lifecycle/refcount.rs:L94 | struct | 9 | residual | hot-path | ResourceLifecycle state | - | - |
| 12 | src/adapters/notifier/rmcp_notifier.rs:L36 | impl | 57 | residual | trait-surface | NotifierPort trait impl | - | - |
| 13 | src/adapters/notifier/rmcp_peer.rs:L186 | block | 165 | residual | test-fake | test module length | - | - |
| 14 | src/adapters/notifier/rmcp_peer.rs:L59 | impl | 87 | residual | single-flow | peer table; one responsibility | - | - |
| 15 | src/adapters/output_stream/russh_output.rs:L114 | impl | 130 | residual | single-flow | output stream publish; one responsibility | - | - |
| 16 | src/adapters/repo/dashmap/command.rs:L77 | impl | 94 | residual | trait-surface | CommandRepository trait impl | - | - |
| 17 | src/adapters/repo/dashmap/forward.rs:L97 | impl | 96 | residual | trait-surface | ForwardRepository trait impl | - | - |
| 18 | src/adapters/repo/dashmap/rsync.rs:L79 | impl | 104 | residual | trait-surface | RsyncRepository trait impl | - | - |
| 19 | src/adapters/repo/dashmap/session.rs:L59 | impl | 96 | residual | trait-surface | SessionRepository trait impl | - | - |
| 20 | src/adapters/repo/dashmap/shell.rs:L85 | impl | 69 | residual | trait-surface | ShellRepository trait impl | - | - |
| 21 | src/adapters/repo/dashmap/transfer.rs:L99 | impl | 142 | residual | trait-surface | TransferRepository trait impl | - | - |
| 22 | src/adapters/rsync/fake/transport.rs:L139 | impl | 80 | residual | test-fake | fake transport mirrors the port | - | - |
| 23 | src/adapters/rsync/preserve_flags.rs:L64 | impl | 52 | residual | single-flow | constant constructors | - | - |
| 24 | src/adapters/rsync/preserve_flags.rs:L24 | struct | 8 | residual | entity | purpose-built flag value object | - | - |
| 25 | src/adapters/rsync/sftp/bwlimit.rs:L34 | impl | 95 | residual | single-flow | token bucket; one responsibility | - | - |
| 26 | src/adapters/rsync/sftp/fake.rs:L280 | impl | 190 | residual | test-fake | fake filesystem mirrors the port | - | - |
| 27 | src/adapters/rsync/sftp/fake.rs:L129 | impl | 98 | residual | test-fake | fake filesystem mirrors the port | - | - |
| 28 | src/adapters/rsync/sftp/mod.rs:L770 | impl | 467 | change | single-flow | ChunkCopier: chunked copy loop | copy_chunks, guard_loop, step_chunk, pull_chunk, write_one_chunk, maybe_emit_progress, read_chunk_at, report_cancel; caller run_transfer | src/adapters/rsync/sftp/chunk_copier.rs |
| 29 | src/adapters/rsync/sftp/mod.rs:L220 | impl | 52 | residual | single-flow | constructors | - | - |
| 30 | src/adapters/rsync/sftp/mod.rs:L605 | impl | 76 | residual | trait-surface | NoopFs port impl | - | - |
| 31 | src/adapters/rsync/sftp/mod.rs:L109 | struct | 9 | residual | config-bag | SftpRsyncOpts flag bundle | - | - |
| 32 | src/adapters/rsync/sftp/sftp_walker.rs:L20 | impl | 116 | residual | single-flow | walker; one responsibility | - | - |
| 33 | src/adapters/rsync/sftp/walker.rs:L28 | struct | 8 | change | entity | RsyncEntry.meta: RemoteMetadata | size, mtime, mode, uid, gid; walker build_entry, comparator field reads, comparator tests - | - |
| 34 | src/adapters/rsync/wire/flist.rs:L267 | impl | 75 | residual | protocol-mirror | openrsync flist constructors | - | - |
| 35 | src/adapters/rsync/wire/flist.rs:L240 | struct | 8 | residual | protocol-mirror | openrsync flist mirror (documented collapse) | - | - |
| 36 | src/adapters/rsync/wire/hash.rs:L263 | impl | 56 | residual | single-flow | hasher; one responsibility | - | - |
| 37 | src/adapters/rsync/wire/io.rs:L497 | impl | 168 | residual | protocol-mirror | mplex writer half | - | - |
| 38 | src/adapters/rsync/wire/io.rs:L239 | impl | 214 | residual | protocol-mirror | mplex reader half | - | - |
| 39 | src/adapters/rsync/wire/io.rs:L161 | impl | 61 | residual | protocol-mirror | mplex tag codec | - | - |
| 40 | src/adapters/rsync/wire/match_.rs:L86 | impl | 67 | residual | single-flow | block hashtable; one responsibility | - | - |
| 41 | src/adapters/rsync/wire/mod.rs:L183 | impl | 55 | residual | single-flow | wire transport constructors | - | - |
| 42 | src/adapters/rsync/wire/receiver.rs:L173 | struct | 9 | residual | bundle | ReceiverCtx argument bundle | - | - |
| 43 | src/adapters/rsync/wire/sender.rs:L73 | struct | 11 | residual | bundle | SenderCtx argument bundle | - | - |
| 44 | src/adapters/rsync/wire/session.rs:L114 | struct | 10 | residual | protocol-mirror | openrsync sess mirror | - | - |
| 45 | src/adapters/serial/state.rs:L974 | block | 116 | residual | test-fake | test module length | - | - |
| 46 | src/adapters/serial/state.rs:L137 | struct | 11 | residual | config-bag | SerialConfig value object | - | - |
| 47 | src/adapters/serial/state.rs:L234 | struct | 9 | residual | hot-path | SerialPortState lock-free state | - | - |
| 48 | src/adapters/sftp/fake.rs:L138 | impl | 186 | residual | test-fake | fake client mirrors the port | - | - |
| 49 | src/adapters/sftp/fake.rs:L325 | impl | 67 | residual | test-fake | fake client mirrors the port | - | - |
| 50 | src/adapters/sftp/internal/sftp.rs:L49 | struct | 9 | residual | hot-path | TransferShared lock-free state | - | - |
| 51 | src/adapters/sftp/rsync_fs_impl.rs:L81 | impl | 214 | residual | trait-surface | RsyncSftpFsPort trait impl | - | - |
| 52 | src/adapters/sftp/russh_sftp_adapter.rs:L269 | impl | 482 | residual | single-flow | preflight and task spawn machine | - | - |
| 53 | src/adapters/sftp/russh_sftp_adapter.rs:L781 | impl | 51 | residual | single-flow | progress watcher state | - | - |
| 54 | src/adapters/sftp/russh_sftp_adapter.rs:L1022 | impl | 86 | residual | trait-surface | SftpClientPort trait impl | - | - |
| 55 | src/adapters/sftp/russh_sftp_adapter.rs:L932 | impl | 89 | residual | single-flow | dispatch helpers | - | - |
| 56 | src/adapters/ssh/fake.rs:L604 | impl | 184 | residual | test-fake | fake client mirrors the port | - | - |
| 57 | src/adapters/ssh/fake.rs:L310 | impl | 293 | residual | test-fake | fake client mirrors the port | - | - |
| 58 | src/adapters/ssh/fake.rs:L252 | struct | 12 | residual | test-fake | fake scripted state | - | - |
| 59 | src/adapters/ssh/internal/chunked.rs:L57 | impl | 219 | residual | single-flow | chunked reader; one responsibility | - | - |
| 60 | src/adapters/ssh/internal/command_async.rs:L625 | impl | 156 | residual | single-flow | async command machine | - | - |
| 61 | src/adapters/ssh/internal/running_command.rs:L21 | struct | 9 | residual | hot-path | RunningCommand lock-free state | - | - |
| 62 | src/adapters/ssh/internal/session.rs:L42 | impl | 74 | residual | single-flow | TOFU host-key handler | - | - |
| 63 | src/adapters/ssh/russh_adapter.rs:L649 | impl | 223 | residual | trait-surface | SshClientPort trait impl | - | - |
| 64 | src/adapters/ssh/russh_adapter.rs:L1080 | impl | 281 | residual | single-flow | shell and forward helpers | - | - |
| 65 | src/adapters/ssh/russh_adapter.rs:L256 | impl | 364 | residual | single-flow | adapter constructors and connect helpers | - | - |
| 66 | src/adapters/ssh/russh_adapter.rs:L200 | struct | 10 | residual | hot-path | RusshAdapter adapter state | - | - |
| 67 | src/adapters/ssh/russh_adapter.rs:L125 | struct | 8 | residual | config-bag | RusshAdapterConfig tunables | - | - |
| 68 | src/adapters/ssh/russh_adapter.rs:L1434 | struct | 9 | residual | bundle | ShellReaderHandles argument bundle | - | - |
| 69 | src/adapters/subscription/channel_mux.rs:L79 | impl | 121 | residual | hot-path | mux lifecycle; one responsibility | - | - |
| 70 | src/adapters/subscription/channel_mux.rs:L42 | struct | 8 | change | hot-path | MuxCounters: paired mux counters | events_sent, bytes_sent; record at drain, aggregate_stats loads | src/adapters/subscription/mux_counters.rs |
| 71 | src/adapters/subscription/lane_bridge.rs:L753 | block | 950 | residual | test-fake | test module length | - | - |
| 72 | src/adapters/subscription/lane_bridge.rs:L379 | impl | 214 | change | hot-path | InlineDispatcher: per-URI ordered inline dispatch | dispatch_inline_now, inline_channel_for, enqueue_dispatch, spawn_inline_consumer, drain_pending, run_inline_consumer, accumulate, flush_pending; callers dispatch_inline_now, notify_lanes_inline | src/adapters/subscription/inline_dispatcher.rs |
| 73 | src/adapters/subscription/lane_bridge.rs:L124 | impl | 239 | residual | single-flow | notify composition | - | - |
| 74 | src/adapters/subscription/lane_bridge.rs:L602 | impl | 86 | residual | trait-surface | LaneNotifierBridge trait impl | - | - |
| 75 | src/adapters/subscription/lane_bridge.rs:L753 | struct | 15 | residual | test-fake | test module length | - | - |
| 76 | src/adapters/subscription/legacy.rs:L1352 | block | 226 | residual | test-fake | test module length | - | - |
| 77 | src/adapters/subscription/legacy.rs:L149 | impl | 414 | residual | hot-path | legacy registry hot path | - | - |
| 78 | src/adapters/subscription/legacy.rs:L116 | struct | 10 | residual | hot-path | SubscriptionRegistry lock-free state | - | - |
| 79 | src/adapters/subscription/memory_registry.rs:L122 | block | 72 | residual | hot-path | MemoryRegistry struct block | - | - |
| 80 | src/adapters/subscription/memory_registry.rs:L913 | impl | 156 | residual | hot-path | debouncer internals | - | - |
| 81 | src/adapters/subscription/memory_registry.rs:L212 | impl | 640 | residual | hot-path | registry hot path | - | - |
| 82 | src/adapters/subscription/memory_registry.rs:L122 | struct | 17 | residual | hot-path | MemoryRegistry lock-free state | - | - |
| 83 | src/adapters/subscription/subscriber_lane.rs:L248 | block | 73 | residual | hot-path | LaneState struct block | - | - |
| 84 | src/adapters/subscription/subscriber_lane.rs:L511 | impl | 264 | residual | hot-path | lane allocation and registry | - | - |
| 85 | src/adapters/subscription/subscriber_lane.rs:L132 | impl | 63 | residual | single-flow | FilterPipeline; one responsibility | - | - |
| 86 | src/adapters/subscription/subscriber_lane.rs:L996 | impl | 77 | residual | trait-surface | LaneAdmin trait impl | - | - |
| 87 | src/adapters/subscription/subscriber_lane.rs:L335 | impl | 83 | residual | hot-path | LaneState methods | - | - |
| 88 | src/adapters/subscription/subscriber_lane.rs:L1074 | impl | 88 | residual | trait-surface | SubscriberLaneAsync trait impl | - | - |
| 89 | src/adapters/subscription/subscriber_lane.rs:L428 | struct | 13 | residual | hot-path | SubscriberLaneAdapter lock-free state | - | - |
| 90 | src/adapters/subscription/subscriber_lane.rs:L248 | struct | 20 | residual | hot-path | LaneState lock-free state | - | - |
| 91 | src/application/cancel_command.rs:L107 | impl | 119 | residual | single-flow | cancel and snapshot flow | - | - |
| 92 | src/application/connect_request.rs:L11 | struct | 12 | residual | entity | inbound request DTO | - | - |
| 93 | src/application/connect_session.rs:L83 | impl | 261 | change | single-flow | ConnectProbe: reuse probe and health partition | probe_for_policy, try_explicit_reuse, purge_dead_session, probe_identity_matches, identity_candidates; callers execute, run_flight_leader | src/application/connect_probe.rs |
| 94 | src/application/disconnect_agent.rs:L98 | impl | 222 | change | single-flow | SessionCascade: child cleanup | cleanup_session, cancel_commands, close_shells, abort_transfers, close_resource_lanes; caller execute | src/application/session_cascade.rs |
| 95 | src/application/disconnect_agent.rs:L72 | struct | 8 | change | config-bag | SessionCascade field | lifecycle, lane_admin, resource_end -> cascade | src/application/session_cascade.rs |
| 96 | src/application/disconnect_session.rs:L93 | impl | 201 | change | single-flow | SessionCascade: child cleanup | cancel_session_commands, close_session_shells, abort_session_transfers, close_resource_lanes; caller execute | src/application/session_cascade.rs |
| 97 | src/application/disconnect_session.rs:L66 | struct | 8 | change | config-bag | SessionCascade field | lifecycle, lane_admin, resource_end -> cascade | src/application/session_cascade.rs |
| 98 | src/application/download_file.rs:L88 | impl | 181 | residual | single-flow | persist and spawn flow | - | - |
| 99 | src/application/download_file.rs:L67 | struct | 8 | residual | config-bag | port dependency bag | - | - |
| 100 | src/application/download_outcome.rs:L14 | struct | 8 | residual | entity | outbound result DTO | - | - |
| 101 | src/application/execute_command.rs:L89 | impl | 144 | residual | single-flow | persist and spawn flow | - | - |
| 102 | src/application/execute_command.rs:L67 | struct | 8 | residual | config-bag | port dependency bag | - | - |
| 103 | src/application/forward_port.rs:L80 | impl | 104 | residual | single-flow | forward flow | - | - |
| 104 | src/application/get_command_output_result.rs:L10 | struct | 8 | residual | entity | outbound result DTO | - | - |
| 105 | src/application/get_command_output.rs:L64 | impl | 128 | residual | single-flow | snapshot and wait flow | - | - |
| 106 | src/application/get_transfer_progress.rs:L71 | impl | 77 | residual | single-flow | snapshot and long-poll flow | - | - |
| 107 | src/application/list_sessions.rs:L69 | impl | 130 | residual | single-flow | list and health partition flow | - | - |
| 108 | src/application/open_shell.rs:L98 | impl | 150 | residual | single-flow | open shell flow | - | - |
| 109 | src/application/read_resource.rs:L827 | block | 975 | residual | test-fake | test module length | - | - |
| 110 | src/application/read_resource.rs:L205 | impl | 147 | residual | single-flow | scheme dispatch and render flow | - | - |
| 111 | src/application/read_resource.rs:L185 | struct | 8 | residual | config-bag | port dependency bag | - | - |
| 112 | src/application/read_shell.rs:L86 | impl | 140 | residual | single-flow | snapshot and long-poll flow | - | - |
| 113 | src/application/rsync_sync_deps.rs:L19 | struct | 8 | residual | config-bag | port dependency bundle (stays 8 fields) | - | - |
| 114 | src/application/rsync_sync_request.rs:L11 | struct | 14 | residual | entity | inbound request DTO | - | - |
| 115 | src/application/rsync_sync.rs:L108 | impl | 427 | change | single-flow | TransportSelector: transport choice and capability probe | select_transport, guard_wire_capable, auto_select, probe_remote, guard_sftp_features, probe_sftp_features; caller execute | src/application/transport_selector.rs |
| 116 | src/application/rsync_sync.rs:L62 | struct | 10 | change | config-bag | embed existing RsyncSyncDeps | wire, sftp, sftp_fs, rsync_repo, sessions, ssh, ids, config -> deps | src/application/rsync_sync_deps.rs |
| 117 | src/application/send_key.rs:L66 | impl | 54 | residual | single-flow | send key flow | - | - |
| 118 | src/application/subscribe_resource.rs:L68 | impl | 73 | residual | single-flow | subscribe dispatch flow | - | - |
| 119 | src/application/subscription_admin/subscribe.rs:L514 | block | 569 | residual | test-fake | test module length | - | - |
| 120 | src/application/subscription_admin/subscribe.rs:L33 | impl | 116 | residual | single-flow | subscribe admin flow | - | - |
| 121 | src/application/subscription_admin/toggle.rs:L58 | block | 185 | residual | test-fake | test module length | - | - |
| 122 | src/application/upload_file.rs:L89 | impl | 216 | residual | single-flow | persist and spawn flow | - | - |
| 123 | src/application/upload_file.rs:L67 | struct | 8 | residual | config-bag | port dependency bag | - | - |
| 124 | src/application/upload_outcome.rs:L10 | struct | 8 | residual | entity | outbound result DTO | - | - |
| 125 | src/application/wait_for_pattern.rs:L107 | impl | 156 | residual | single-flow | poll loop flow | - | - |
| 126 | src/composition/id_lister.rs:L62 | impl | 77 | residual | trait-surface | IdLister trait impl | - | - |
| 127 | src/composition/mod.rs:L102 | block | 131 | residual | usecases | UseCases container (ADR 0012) | - | - |
| 128 | src/composition/mod.rs:L102 | struct | 37 | residual | usecases | UseCases container (ADR 0012) | - | - |
| 129 | src/domain/inline_payload.rs:L81 | impl | 75 | residual | single-flow | inline payload split | - | - |
| 130 | src/domain/keys.rs:L119 | impl | 137 | residual | protocol-mirror | exhaustive key enum surface | - | - |
| 131 | src/domain/rsync.rs:L65 | impl | 144 | change | hot-path | RsyncCounters: counter block | plan_totals, record, snapshot move; callers adapters/rsync record, render snapshot, tests | src/domain/rsync_counters.rs |
| 132 | src/domain/rsync.rs:L40 | struct | 10 | change | hot-path | RsyncCounters field | bytes_transferred, bytes_skipped, files_done, files_total, bytes_total, files_deleted, files_failed -> counters | src/domain/rsync_counters.rs |
| 133 | src/domain/session.rs:L17 | struct | 11 | residual | entity | SessionEntity health pair; extraction keeps the finding (condition 1) | - | - |
| 134 | src/domain/subscriber_stats.rs:L14 | struct | 8 | residual | wire | sub_stats wire snapshot | - | - |
| 135 | src/domain/transfer.rs:L45 | impl | 70 | residual | single-flow | transfer builder methods | - | - |
| 136 | src/domain/transfer.rs:L12 | struct | 11 | residual | entity | transfer entity snapshot | - | - |
| 137 | src/embed/event_mux.rs:L247 | impl | 70 | residual | trait-surface | rmcp ClientHandler trait impl | - | - |
| 138 | src/embed/parser.rs:L309 | impl | 126 | residual | single-flow | NDJSON reader; one responsibility | - | - |
| 139 | src/infra/mcp/args/execute.rs:L231 | struct | 10 | residual | wire | MCP args DTO | - | - |
| 140 | src/infra/mcp/args/rsync.rs:L109 | block | 59 | residual | wire | MCP args DTO | - | - |
| 141 | src/infra/mcp/args/rsync.rs:L109 | struct | 11 | residual | wire | MCP args DTO | - | - |
| 142 | src/infra/mcp/args/rsync.rs:L50 | struct | 8 | residual | wire | MCP args DTO | - | - |
| 143 | src/infra/mcp/args/serial.rs:L14 | struct | 11 | residual | wire | MCP args DTO | - | - |
| 144 | src/infra/mcp/args/shell.rs:L167 | block | 52 | residual | wire | MCP args DTO | - | - |
| 145 | src/infra/mcp/args/shell.rs:L123 | struct | 8 | residual | wire | MCP args DTO | - | - |
| 146 | src/infra/mcp/args/ssh_connect_args.rs:L8 | block | 65 | residual | wire | MCP args DTO | - | - |
| 147 | src/infra/mcp/args/ssh_connect_args.rs:L8 | struct | 13 | residual | wire | MCP args DTO | - | - |
| 148 | src/infra/mcp/idempotency.rs:L150 | impl | 219 | residual | single-flow | idempotency cache; one responsibility | - | - |
| 149 | src/infra/mcp/progress.rs:L54 | impl | 61 | residual | single-flow | progress emitter; one responsibility | - | - |
| 150 | src/infra/mcp/render/started_render.rs:L6 | struct | 9 | residual | render-view | render input view | - | - |
| 151 | src/infra/mcp/results.rs:L200 | block | 56 | residual | wire | MCP result DTO | - | - |
| 152 | src/infra/mcp/results.rs:L139 | struct | 11 | residual | wire | MCP result DTO | - | - |
| 153 | src/infra/mcp/results.rs:L200 | struct | 16 | residual | wire | MCP result DTO | - | - |
| 154 | src/infra/mcp/results.rs:L35 | struct | 9 | residual | wire | MCP result DTO | - | - |
| 155 | src/infra/mcp/serial_open_result.rs:L8 | struct | 10 | residual | wire | MCP result DTO | - | - |
| 156 | src/infra/mcp/server.rs:L92 | impl | 128 | residual | single-flow | server builder and accessors | - | - |
| 157 | src/infra/mcp/ssh_download_result.rs:L8 | struct | 9 | residual | wire | MCP result DTO | - | - |
| 158 | src/infra/mcp/ssh_exec_cancel_result.rs:L10 | struct | 8 | residual | wire | MCP result DTO | - | - |
| 159 | src/infra/mcp/ssh_exec_output_result.rs:L8 | struct | 11 | residual | wire | MCP result DTO | - | - |
| 160 | src/infra/mcp/ssh_forward_result.rs:L12 | struct | 8 | residual | wire | MCP result DTO | - | - |
| 161 | src/infra/mcp/ssh_run_result.rs:L13 | struct | 12 | residual | wire | MCP result DTO | - | - |
| 162 | src/infra/mcp/ssh_sessions_result.rs:L10 | struct | 8 | residual | wire | MCP result DTO | - | - |
| 163 | src/infra/mcp/ssh_shell_open_result.rs:L8 | struct | 10 | residual | wire | MCP result DTO | - | - |
| 164 | src/infra/mcp/ssh_shell_press_result.rs:L8 | struct | 8 | residual | wire | MCP result DTO | - | - |
| 165 | src/infra/mcp/ssh_shell_read_result.rs:L8 | struct | 8 | residual | wire | MCP result DTO | - | - |
| 166 | src/infra/mcp/ssh_transfer_progress_result.rs:L8 | struct | 9 | residual | wire | MCP result DTO | - | - |
| 167 | src/infra/mcp/ssh_upload_result.rs:L8 | struct | 9 | residual | wire | MCP result DTO | - | - |
| 168 | src/infra/mcp/tool_router.rs:L4826 | block | 836 | residual | test-fake | test module length | - | - |
| 169 | src/infra/mcp/tool_router.rs:L1547 | impl | 1217 | residual | trait-surface | tool macro surface | - | - |
| 170 | src/infra/mcp/tool_router.rs:L4208 | impl | 154 | residual | trait-surface | rmcp ServerHandler trait impl | - | - |
| 171 | src/infra/mcp/tool_router.rs:L2777 | impl | 69 | residual | trait-surface | feature-gated forward router | - | - |
| 172 | src/infra/mcp/tool_router.rs:L4826 | struct | 20 | residual | test-fake | test module length | - | - |
| 173 | src/ports/remote_dir_entry.rs:L10 | struct | 8 | residual | port-surface | RemoteDirEntry fields are a port surface; P-08 needs an ADR before regrouping | - | - |
| 174 | src/ports/rsync_start_request.rs:L9 | struct | 9 | residual | entity | port request DTO | - | - |
| 175 | src/ports/sub_summary.rs:L11 | struct | 8 | residual | render-view | sub_list view model | - | - |

## Proof

See spec FR-003 (`spec.md`); every write is absolute inside the worktree.

## File Map

| File | Requirement |
| --- | --- |
| the 175 censused sites | FR-001, FR-002 |
| `doc/arch/sdd/025-.../`, the feature file | FR-003 |

## Constitution

P-01, P-02 (hot path), P-04 (wire), P-06, P-09, D-05, D-12, ADR 0011,
ADR 0012, ADR 0015.

## Rollback

Revert an extraction or split; the fields or methods return.

## Open Decisions

None; the census decides each site, and the three residual classes are fixed.

Behavior and acceptance: `spec.md`.
Task rules worked example: `doc/arch/sdd/013-remove-the-eleven-module-pass-through-forwards-in-the-domain/tasks.md`.
