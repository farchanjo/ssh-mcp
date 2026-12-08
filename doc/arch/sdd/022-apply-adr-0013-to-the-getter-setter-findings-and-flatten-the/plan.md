# Implementation Plan: Apply ADR 0013 To Getter-Setter Names And Flatten Nesting

## Overview

53 sites: 28 getter-setter renames and 25 nesting flattens. ADR 0013 is the
rename policy; rmcp `get_info`/`get_prompt` are permanent residuals. No type
move, no widening, no schema change. `no-else` follows in 023.

**Measured outcome.** getter-setter 28 -> 2 (26 renamed; residuals `get_info`/`get_prompt`); nesting-depth 25 -> 0. Watched rules unchanged: one-type 54, shallow 68, pass-through 13, mix 0, switch 0, name 581, no-abbreviation 589. Gates green (2,465 / 2,728); all-features, no-default-features and e2e-vm green; Windows 16 = master set; doc 86 = baseline; allow/expect 175; catalogue unchanged; verify 196/196.

## Census

`speckit validate --offline --full` emits one line per site. Record the rule,
file, item and decision in `plan.md` before editing. Groups: getter-setter
adapters 13, application 7, infra 4, ports 4; nesting adapters 18,
application 6, embed 1.

Decision rules:

- **Rename** a first-party `get_*`/`set_*` to a noun; `findReferences` per
  site; a test name that encodes it moves with its citation.
- **Residual** the rmcp `ServerHandler` methods (`get_info`, `get_prompt`).
- **Flatten** a nested block by early return or a private extracted helper;
  the helper stays private.

## Proof

- `make gates`; `cargo check --no-default-features` (lib, all-targets with
  test-fixtures); `cargo check --all-targets --all-features`; e2e-vm check;
  Windows type-check (`AWS_LC_SYS_NO_ASM=1 cargo check -j4 --target
  x86_64-pc-windows-gnu --lib --target-dir target/wincheck`) with no error
  beyond master's pre-existing 16; `cargo doc --no-deps` not above baseline;
  `make tools-export-check` unchanged; full `speckit verify` 0/0; two
  `speckit validate --offline` runs; widening check output 0; allow/expect
  not above master; per-rule totals on master and branch.
- Every write stays inside the feature worktree (absolute paths; no relative
  write through the main checkout).

## File Map

| File | Requirement |
| --- | --- |
| the 53 censused sites | FR-001 to FR-003 |
| `doc/arch/sdd/022-.../`, the feature file | FR-004 |

## Constitution

P-01 (layer), P-04 (wire), P-06 (gate), P-09 (en-US), D-05 (names), D-12
(one slice), ADR 0013, ADR 0015.

## Rollback

Revert a rename or a flatten; each is local.

## Open Decisions

None; ADR 0013 and the census decide.

## Final Census

# Census 022 - getter-setter and nesting-depth

Base: `4c1f3fc` (master). Policy: ADR 0013 (renames), ADR 0015 (program).
Measured with `speckit validate --offline --full`: getter-setter 28,
nesting-depth 25, 53 total. Line numbers are the base revision.

## getter-setter (28)

| # | Site | Current | Decision |
| --- | --- | --- | --- |
| 1 | src/adapters/notifier/rmcp_peer.rs:71 | `PeerTable::get_or_mint` | rename -> `mint` (ADR 0013) |
| 2 | src/adapters/rsync/sftp/fake.rs:189 | `FakeRsyncSftpFs::get_file` | rename -> `file` (ADR 0013) |
| 3 | src/adapters/rsync/sftp/fake.rs:199 | `FakeRsyncSftpFs::get_meta` | rename -> `meta` (ADR 0013) |
| 4 | src/adapters/ssh/fake.rs:422 | `FakeSshClient::set_connect_gate` | rename -> `connect_gate` (ADR 0013) |
| 5 | src/adapters/subscription/subscriber_lane.rs:395 | `LaneState::set_inline_push` | rename -> `inline_push` (ADR 0013) |
| 6 | src/adapters/subscription/subscriber_lane.rs:1022 | `<SubscriberLaneAdapter as LaneAdmin>::set_filter` | rename -> `filter` (ADR 0013 port surface) |
| 7 | src/adapters/subscription/subscriber_lane.rs:1050 | `<SubscriberLaneAdapter as LaneAdmin>::set_inline_push` | rename -> `inline_push` (ADR 0013 port surface) |
| 8 | src/adapters/subscription/subscriber_lane.rs:1129 | `<SubscriberLaneAdapter as SubscriberLaneAsync>::set_filter` | rename -> `filter` (ADR 0013 port surface) |
| 9 | src/adapters/subscription/subscriber_lane.rs:1355 | test `set_filter_hot_reloads_regex` | rename -> `filter_hot_reloads_regex` |
| 10 | src/adapters/subscription/subscriber_lane.rs:1375 | test `set_filter_rejects_invalid_regex` | rename -> `filter_rejects_invalid_regex` |
| 11 | src/adapters/subscription/subscriber_lane.rs:1737 | test `set_returns_invalid_argument_for_bad_regex` | rename -> `filter_returns_invalid_argument_for_bad_regex` |
| 12 | src/adapters/subscription/subscriber_lane.rs:1749 | test `set_swaps_active_regex` | rename -> `filter_swaps_active_regex` |
| 13 | src/adapters/subscription/subscriber_lane.rs:1757 | test `set_back_to_none_re_enables_passthrough` | rename -> `filter_back_to_none_re_enables_passthrough` |
| 14 | src/application/read_resource.rs:834 | `StubOutput::set_shell` | rename -> `shell` (ADR 0013) |
| 15 | src/application/read_resource.rs:840 | `StubOutput::set_command` | rename -> `command` (ADR 0013) |
| 16 | src/application/read_resource.rs:876 | `StubRegistry::set_tail` | rename -> `tail` (ADR 0013) |
| 17 | src/application/subscription_admin/filter.rs:60 | test `set_filter_hot_reloads_regex` | rename -> `filter_hot_reloads_regex` |
| 18 | src/application/subscription_admin/filter.rs:88 | test `set_filter_invalid_regex_returns_invalid_argument` | rename -> `filter_invalid_regex_returns_invalid_argument` |
| 19 | src/application/subscription_admin/filter.rs:112 | test `set_filter_unknown_returns_sub_not_found` | rename -> `filter_unknown_returns_sub_not_found` |
| 20 | src/application/subscription_admin/filter.rs:125 | test `set_filter_clear_with_none_round_trips` | rename -> `filter_clear_with_none_round_trips` |
| 21 | src/infra/mcp/idempotency.rs:208 | `IdempotencyCache::get_with_fingerprint` | rename -> `with_fingerprint` (ADR 0013) |
| 22 | src/infra/mcp/prompts.rs:205 | free fn `get_prompt` | rename -> `prompt` (first-party, not a trait method) |
| 23 | src/infra/mcp/tool_router.rs:4241 | `<McpSshServer as ServerHandler>::get_info` | residual: rmcp `ServerHandler` method |
| 24 | src/infra/mcp/tool_router.rs:4357 | `<McpSshServer as ServerHandler>::get_prompt` | residual: rmcp `ServerHandler` method |
| 25 | src/ports/lane_admin.rs:57 | `LaneAdmin::set_filter` | rename -> `filter` (ADR 0013 port surface) |
| 26 | src/ports/lane_admin.rs:83 | `LaneAdmin::set_inline_push` | rename -> `inline_push` (ADR 0013 port surface) |
| 27 | src/ports/local_subscriber_lane_async.rs:64 | `LocalSubscriberLaneAsync::set_filter` | rename -> `filter` (ADR 0013 port surface) |
| 28 | src/ports/rsync_sftp_fs.rs:117 | `RsyncSftpFsPort::set_metadata` | rename -> `metadata` (ADR 0013 port surface) |

ADR 0013 cites these port methods under their pre-0014 module paths
(`src/ports/subscriber_lane.rs`); the names are unchanged, so the decision
still covers `LaneAdmin` (the dyn-safe shim that carries them today) and
`LocalSubscriberLaneAsync`. Implementors, fakes, tests and doc comments move
in the same change.

Not censused, kept: `set_metadata_without_session_returns_session_not_found`
(rsync_fs_impl.rs:506), `get_prompt_*` test names (prompts.rs) and
`get_prompt("...")` in `tests/sdd_rmcp_sdk_records.rs` stay; the detector
does not flag them and I-1 edits only censused sites.

## nesting-depth (25)

| # | Site | Shape | Technique |
| --- | --- | --- | --- |
| 1 | src/adapters/lifecycle/refcount.rs:403 | `loop -> match -> if` | collapse the two CAS arms into one `from` match tail, then one `if` at loop depth |
| 2 | src/adapters/lifecycle/refcount.rs:408 | `loop -> match -> if` | same rewrite |
| 3 | src/adapters/repo/dashmap/command.rs:188 | `for -> if let -> if` | hoist `let Some(entry) = ... else { continue }` |
| 4 | src/adapters/rsync/sftp/bwlimit.rs:70 | `loop -> if -> if` | guard-clause the shortfall branch with `continue`, CAS after it |
| 5 | src/adapters/rsync/wire/match_.rs:133 | `else -> for -> if` | `Vec::clear` is a no-op on empty, drop the inner `if` |
| 6 | src/adapters/rsync/wire/receiver.rs:902 | `while let -> if let -> if` | hoist `let Some(meta) = ... else { continue }` |
| 7 | src/adapters/rsync/wire/sender.rs:244 | `loop -> if -> if` | early `continue` on a non-boundary index |
| 8 | src/adapters/sftp/internal/sftp.rs:230 | `loop -> match -> if` | match guard on `ExtendedData { ext: 1 }` |
| 9 | src/adapters/sftp/internal/sftp.rs:238 | `loop -> match -> if` | match guard on `Eof` plus an explicit `Eof` arm |
| 10 | src/adapters/ssh/internal/command_async.rs:80 | `loop -> match -> if` | match guard on `attempt > 1` |
| 11 | src/adapters/ssh/internal/command_async.rs:86 | `loop -> match -> if` | match guard on `handle_open_error(...).await` |
| 12 | src/adapters/ssh/internal/command.rs:168 | `loop -> match -> if` | match guard on `is_transient_open` |
| 13 | src/adapters/ssh/internal/command.rs:206 | `loop -> match -> if` | match guard on `ExtendedData { ext: 1 }` |
| 14 | src/adapters/ssh/internal/command.rs:215 | `loop -> match -> if` | match guard on `Eof` plus an explicit `Eof` arm |
| 15 | src/adapters/ssh/russh_adapter.rs:1406 | `loop -> select -> match -> if let` | extract private `handle_write_request` |
| 16 | src/adapters/subscription/lane_bridge.rs:509 | `loop -> match -> if -> while` | match guard on `remove_if(...).is_some()`; extract `drain_pending` for the `while` |
| 17 | src/adapters/subscription/legacy.rs:289 | `for -> for -> if` | extract private `collect_closed_peer` over a slice |
| 18 | src/adapters/subscription/memory_registry.rs:1061 | `for -> for -> if` | extract private `collect_closed_peer` over a slice |
| 19 | src/application/get_command_output.rs:185 | `loop -> match -> if` | hoist the non-running `return` before the deadline `if` |
| 20 | src/application/read_resource.rs:1756 | `loop -> match -> if` (test) | `let ... else` destructure before the `if` |
| 21 | src/application/read_resource.rs:1794 | `loop -> match -> if` (test) | `let ... else` destructure before the `if` |
| 22 | src/application/rsync_sync.rs:638 | `loop -> match -> if` | bind the event from the match, probe after it |
| 23 | src/application/rsync_sync.rs:648 | `loop -> match -> if let` | extract private `fail_session` with the `if let` at fn depth |
| 24 | src/application/rsync_sync.rs:655 | `loop -> match -> if let` | same helper |
| 25 | src/embed/parser.rs:344 | `loop -> match -> if let` | extract private `next_line` returning `Option<ParseOutcome>` |

No site needs a residual: every one flattens without moving an `.await`, a
guard scope or a side effect. Extracted helpers stay private to their module.

## Master baselines

- `#[allow]`/`#[expect]` count: 175.
- `speckit validate --offline --full`: getter-setter 28, nesting-depth 25,
  one-type-per-file 54, module.shallow 68, module.pass-through 13,
  module.special-general-mix 0, switch.type-code 0, name.hard-to-describe 581,
  no-abbreviation 589.
- Full `speckit verify`: 192 passed, 0 failed, 0 unbound.
- Windows `--lib` type-check: 16 errors (Strategy x6, FLIST_TOP_LEVEL x3,
  ITEM_TRANSFER x2, spawn_signal_listener, tokio::signal::unix, `unix` in
  `os` x3) plus the summary line.
- `cargo doc --no-deps`: 86 warnings.

## Outcome

- getter-setter: 26 renamed (13 methods, 13 sites incl. 1 inherent, 3 port
  traits, 1 free fn, 9 test names), 2 residuals (rmcp `get_info`,
  `get_prompt`). Branch total 2, master 28.
- nesting-depth: 25 flattened, 0 residual. Branch total 0, master 25.
- `branch.else`: 0 before, 0 after (one multi-line let-else was reshaped to
  a `match` binding because the rule matches only a line-leading `else`).
- No watched rule rose; no `#[allow]`/`#[expect]` added (175 both sides).
- Renamed test names: `filter_hot_reloads_regex` (x2 modules),
  `filter_rejects_invalid_regex`, `filter_returns_invalid_argument_for_bad_regex`,
  `filter_swaps_active_regex`, `filter_back_to_none_re_enables_passthrough`,
  `filter_invalid_regex_returns_invalid_argument`,
  `filter_unknown_returns_sub_not_found`, `filter_clear_with_none_round_trips`.
  Full `speckit verify` is 196 passed, 0 failed, 0 unbound, so no live
  citation referenced them.
- The 53 census rows are recorded at `:59-104`; T001-T004 are ticked.

Census format follows `doc/arch/sdd/017-census-and-rename-the-production-names-name-hard-to-describe/plan.md`.
