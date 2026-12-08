# Implementation Plan: Flatten The Remaining No Else Findings Outside Rsync And Sftp

Policy and residual classes: `doc/arch/sdd/023-flatten-the-no-else-findings-in-the-rsync-and-sftp-adapters/spec.md`.

## Overview

85 sites across infra/mcp 32, ssh 18, application 12 (rsync_sync included), embed 6, subscription
5, output_stream 3, config 2, serial 2, and one each in auth,
connect_flight, lifecycle, composition and ports. Policy is 023's: flatten
when equal or clearer, residual by class (R1 symmetric value, R2 await/`?`
move, R3 duplicate tail, R4 boolean chain, `cfg` mirror, test code).
No ADR.

**Measured outcome.** 42 flattened (infra/mcp 18, ssh 13, application 5, embed 2, config 2, subscription 1, auth 1); 43 residuals (R1 32, R2 6, R3 1, R4 2, test 1, macro 1). no-else 120 -> 78. Retired rules unchanged (branch.else 0, nesting 0, getter-setter 2, one-type 54, shallow 68, pass-through 13, mix 0, switch 0); allow/expect 175 = master (counts `#[allow`/`#[expect` lines in src and tests; 169 in src only; equal on both trees). Gates green (2,465 / 2,728); all checks green; Windows 16 = master; doc at baseline; catalogue unchanged; verify 202/202; focused suites 360/395/310/105; smoke 12/12/9.

## Census

`speckit validate --offline --full` emits one line per site. Record file,
line, decision and residual class in `plan.md` first.

## Proof

The full 020-023 set: gate, no-default-features (lib, all-targets with
test-fixtures), all-features, e2e-vm, Windows equal to master's 16, doc
baseline, catalogue, full verify 0/0, validate twice, widening check 0,
allow/expect not above master, per-rule totals on master and branch, absolute
in-worktree writes. Focused suites: ssh, subscription, infra/mcp, embed.

## File Map

| File | Requirement |
| --- | --- |
| the 85 censused files | FR-001, FR-002 |
| `doc/arch/sdd/024-.../`, the feature file | FR-003 |

## Constitution

P-01, P-04, P-06, P-09, D-05, D-12, ADR 0015.

## Rollback

Revert a flatten; the branch returns.

## Open Decisions

None; the census decides each site.

## Final Census

## Census 024 - remaining no-else sites outside rsync and sftp

Base: `1f4bc7e` (master). Policy: ADR 0015, feature 024 spec/plan, feature 023
residual classes. Measured with `speckit validate --offline --full`: 120
no-else total, 85 in scope (rsync 53 + sftp 19 excluded).

Decision classes are 023's (`doc/arch/sdd/023-flatten-the-no-else-findings-in-the-rsync-and-sftp-adapters/plan.md`), plus `test` (test-module code) and `macro` (a `select!` `else` with no plain equivalent).

| # | Site | Shape | Decision |
| ---: | --- | --- | --- |
| 1 | src/infra/mcp/tool_router.rs:274 | tail value if/else, await arm in `render_error_smart` | flatten: guard return |
| 2 | src/infra/mcp/tool_router.rs:831 | match-arm value if/else in `classify_error` (ARG_TAGS) | residual R1 |
| 3 | src/infra/mcp/tool_router.rs:876 | match-arm value if/else (TRANSPORT_TAGS) | residual R1 |
| 4 | src/infra/mcp/tool_router.rs:885 | match-arm value if/else (SFTP_TAGS) | residual R1 |
| 5 | src/infra/mcp/tool_router.rs:1019 | `if let`/else in `parse_address`, `?` arm | flatten: `let ... else` return |
| 6 | src/infra/mcp/tool_router.rs:1458 | `let filter = if/else` | residual R1 |
| 7 | src/infra/mcp/tool_router.rs:3250 | loop statement if/else in base64 decode, `?` | flatten: guard `continue` |
| 8 | src/infra/mcp/tool_router.rs:3827 | match-arm tail if/else in `batch_step` | flatten: guard return |
| 9 | src/infra/mcp/tool_router.rs:3882 | loop statement if/else push in `batch_entries` | flatten: guard `continue` |
| 10 | src/infra/mcp/tool_router.rs:3904 | loop statement if/else push in `build_batch_views` | flatten: guard `continue` |
| 11 | src/infra/mcp/resource_handlers.rs:465 | `let fetch = if/else` | residual R1 |
| 12 | src/infra/mcp/resource_handlers.rs:773 | `let cap = if/else` | residual R1 |
| 13 | src/infra/mcp/render/subscription.rs:138 | `push_str(if/else)` | residual R1 |
| 14 | src/infra/mcp/render/subscription.rs:181 | const fn tail if/else | flatten: guard return |
| 15 | src/infra/mcp/render/sftp.rs:282 | tail if/else in `compute_percent` | flatten: guard return |
| 16 | src/infra/mcp/render/execute.rs:148 | match-arm tail if/else | flatten: guard return |
| 17 | src/infra/mcp/render/execute.rs:241 | `if let`/else returning slice in `extract_time` | flatten: `let ... else` return |
| 18 | src/infra/mcp/render/execute.rs:343 | `let status_label = if/else` | residual R1 |
| 19 | src/infra/mcp/render/execute.rs:444 | const fn tail if/else | flatten: guard return |
| 20 | src/infra/mcp/render/execute.rs:459 | const fn tail if/else | flatten: guard return |
| 21 | src/infra/mcp/render/connection.rs:201 | `push_str(if/else)` | residual R1 |
| 22 | src/infra/mcp/render/connection.rs:264 | `push_str(if/else)` | residual R1 |
| 23 | src/infra/mcp/render/connection.rs:275 | `if let`/else returning slice in `extract_time` | flatten: `let ... else` return |
| 24 | src/infra/mcp/render/connection.rs:286 | tail if/else in `format_host` | flatten: guard return |
| 25 | src/infra/mcp/prompts.rs:349 | `let prefix_clause = if/else` | residual R1 |
| 26 | src/infra/mcp/idempotency.rs:446 | match-arm value if/else (Done) | residual R1 |
| 27 | src/infra/mcp/idempotency.rs:453 | match-arm value if/else (Pending) | residual R1 |
| 28 | src/infra/mcp/helpers/output.rs:122 | `else if` chain in `format_bytes_human` | flatten: guard return |
| 29 | src/infra/mcp/helpers/output.rs:125 | `else if` chain in `format_bytes_human` | flatten: guard return |
| 30 | src/infra/mcp/helpers/output.rs:128 | trailing `else` in `format_bytes_human` | flatten: tail literal |
| 31 | src/infra/mcp/helpers/output.rs:176 | statement `else if` with shared tail | residual R3 |
| 32 | src/infra/mcp/helpers/error.rs:85 | closure tail if/else inside `map` | flatten: guard return |
| 33 | src/adapters/ssh/russh_adapter.rs:518 | statement if/else, one spawn per arm | residual R1 |
| 34 | src/adapters/ssh/russh_adapter.rs:827 | `map_err` closure tail if/else | flatten: guard return |
| 35 | src/adapters/ssh/internal/session.rs:75 | match-arm statement if/else, warn per arm | flatten: guard return |
| 36 | src/adapters/ssh/internal/client.rs:88 | `let compression = if/else` | residual R1 |
| 37 | src/adapters/ssh/internal/client.rs:102 | `let timeout = if/else` | residual R1 |
| 38 | src/adapters/ssh/internal/client.rs:149 | `if let`/else in `parse_address`, `?` arm | flatten: `let ... else` return |
| 39 | src/adapters/ssh/internal/client.rs:400 | `if let`/else with for-loop else | flatten: `match` |
| 40 | src/adapters/ssh/internal/chunked.rs:127 | `let want = if/else` | residual R1 |
| 41 | src/adapters/ssh/internal/chunked.rs:232 | `let block = if/else` | residual R1 |
| 42 | src/adapters/ssh/internal/chunked.rs:289 | loop statement if/else, else exits the budget | flatten: guard `continue` |
| 43 | src/adapters/ssh/fake.rs:490 | closure tail if/else (connect) | flatten: guard return |
| 44 | src/adapters/ssh/fake.rs:503 | closure tail if/else (health) | flatten: guard return |
| 45 | src/adapters/ssh/fake.rs:516 | closure tail if/else (disconnect) | flatten: guard return |
| 46 | src/adapters/ssh/fake.rs:529 | closure tail if/else (execute) | flatten: guard return |
| 47 | src/adapters/ssh/fake.rs:542 | closure tail if/else (exec async) | flatten: guard return |
| 48 | src/adapters/ssh/fake.rs:559 | closure tail if/else (open shell) | flatten: guard return |
| 49 | src/adapters/ssh/fake.rs:572 | closure tail if/else (write shell) | flatten: guard return |
| 50 | src/adapters/ssh/fake.rs:585 | closure tail if/else (close shell) | flatten: guard return |
| 51 | src/application/rsync_sync.rs:456 | tail if/else `Result` in `guard_session` | flatten: guard return |
| 52 | src/application/rsync_sync.rs:470 | tail if/else `Result` in `guard_session_cap` | flatten: guard return |
| 53 | src/application/rsync_sync.rs:594 | tail if/else in `infer_direction` | flatten: guard return |
| 54 | src/application/read_shell.rs:132 | `let (status, snapshot) = if/else`, await + `?` both arms | residual R2 |
| 55 | src/application/read_resource.rs:529 | `let (stdout_start, stderr_start) = if/else` | residual R1 |
| 56 | src/application/read_resource.rs:540 | `let stderr_end = if/else` | residual R1 |
| 57 | src/application/read_resource.rs:570 | tail if/else in `capped_stderr_end` | flatten: guard return |
| 58 | src/application/open_shell.rs:203 | match-arm tail if/else, await both paths | residual R2 |
| 59 | src/application/get_transfer_progress.rs:110 | `let final_entity = if/else`, await + `?` arm | residual R2 |
| 60 | src/application/get_transfer_progress.rs:156 | tail if/else in `compute_deadline` | flatten: guard return |
| 61 | src/application/get_command_output.rs:104 | `let timed_out = if/else`, await + `?` arm | residual R2 |
| 62 | src/application/subscription_admin/query.rs:118 | test-module `let kind = if/else` | residual test |
| 63 | src/embed/signals.rs:75 | tail `if let`/else, warn in else | residual R1 |
| 64 | src/embed/parser.rs:386 | tail if/else in `io_error_outcome` | flatten: guard return |
| 65 | src/embed/parser.rs:407 | `Ok(if/else)` value expression | residual R1 |
| 66 | src/embed/parser.rs:416 | statement `if/else` over a boolean chain | residual R4 |
| 67 | src/embed/parser.rs:432 | const fn tail if/else in `line_status` | flatten: guard return |
| 68 | src/embed/dispatcher.rs:408 | `let event = if/else`, await both arms | residual R2 |
| 69 | src/adapters/subscription/subscriber_lane.rs:526 | struct-field if/else (capacity) | residual R1 |
| 70 | src/adapters/subscription/subscriber_lane.rs:648 | tail if/else `Result` in `reserve_total` | flatten: guard return |
| 71 | src/adapters/subscription/subscriber_lane.rs:675 | `let capacity = if/else` | residual R1 |
| 72 | src/adapters/subscription/subscriber_lane.rs:1056 | `else if` over a boolean chain (inline counter) | residual R4 |
| 73 | src/adapters/subscription/memory_registry.rs:835 | `let disposition = if/else` | residual R1 |
| 74 | src/adapters/output_stream/russh_output.rs:255 | `let stdout = if/else` | residual R1 |
| 75 | src/adapters/output_stream/russh_output.rs:260 | `let remaining = if/else` | residual R1 |
| 76 | src/adapters/output_stream/russh_output.rs:266 | `let stderr = if/else` | residual R1 |
| 77 | src/adapters/config/internal/mod.rs:813 | tail if/else in flush-bytes resolver | flatten: guard return |
| 78 | src/adapters/config/internal/mod.rs:892 | tail if/else in read-max resolver | flatten: guard return |
| 79 | src/adapters/serial/state.rs:372 | `let max_buffer_size = if/else` | residual R1 |
| 80 | src/adapters/serial/state.rs:626 | `select!` `else => break` | residual macro |
| 81 | src/adapters/auth/agent_auth.rs:40 | tail if/else `Ok` values | flatten: guard return |
| 82 | src/adapters/connect_flight/connect_flight_adapter.rs:117 | `let outcome = if let/else`, `await` in else | residual R2 |
| 83 | src/adapters/lifecycle/leak_watcher.rs:126 | `let task = if/else`, spawn per arm | residual R1 |
| 84 | src/composition/prod.rs:842 | `let app = if/else` then method chain | residual R1 |
| 85 | src/ports/output_stream.rs:156 | `let remaining = if/else` | residual R1 |

Totals: flatten 42, residual 43 (R1 32, R2 6, R3 1, R4 2, test 1, macro 1).
Reconciled against `speckit validate --offline`: 85 rows = 42 flattened + 43
residual; the 43 residual rows map one-to-one to the 43 in-scope findings the
post-change run still reports (no residual row lost, no flattened row reported).
The earlier line said 41/44 and R2 7; the table was always 42/43 and R2 6.
No new `allow`/`expect`, no visibility widening, no schema change, tests
unchanged (site 62 stays as it is).
