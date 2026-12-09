# Implementation Plan: Default Bounded Summary Listings

## Overview

All five listing tools answer with a bounded grouped summary by default and
with today's per-entry listing only under an explicit `summary=false`. One
boolean argument per tool, default `true`; `ssh_sessions` keeps its existing
`summary` field and flips its default. Detail output is byte-identical to
v7.3.0. The wire change is breaking and is decided by ADR 0023, with a major
version bump as a consequence (`Cargo.toml` is not touched here).

## Technical Approach

1. **Args** (`src/infra/mcp/args/`): add `summary: Option<bool>` to
   `SshCommandsArgs` (`execute.rs`), `SubListArgs` (`sub_list_args.rs`),
   `SerialListPortsArgs` (`serial_list_ports_args.rs`) and
   `SerialListOpenArgs` (`serial_list_open_args.rs`), each with a
   `#[schemars(default = "default_summary")]` helper returning `true`. Flip
   `default_summary` in `args/connection.rs` to `Some(true)` and keep the field
   on `SshSessionsArgs`. The two serial structs stop being empty; re-check
   their `empty_structs_with_brackets` allowance.
2. **Application counts** (`src/application/`): compute counts over the full
   filtered set before the `max_items` truncation. Add a `summary` flag to
   `ListCommandsRequest` and `ListSubsRequest` (sessions already has one), an
   outbound counts DTO per tool (`SessionCounts`, `CommandCounts`, `SubCounts`)
   with fixed fields for closed enums and `BTreeMap` for open keys, and an
   `Option<Counts>` on each outcome. The default path keeps building the entry
   vector; under summary the use case returns the counts plus `total` and an
   empty entry vector. Sessions still probe unless `probe=false`.
3. **Render** (`src/infra/mcp/render/`): extend `sessions_summary_render` /
   `sessions_summary_json` (`connection.rs`), add `commands_summary_render` /
   `commands_summary_json` (`execute.rs`), `list_summary_render` /
   `list_summary_structured` (`subscription.rs`) and
   `serial_list_ports_summary_render` / `serial_list_open_summary_render`
   (`serial.rs`). Keys sort deterministically (numeric baud ascending, strings
   lexicographic); zero-valued closed-enum keys always render; `(none)` and
   `(unlabelled)` are the empty-key groups; `WARN:` and `NEXT:` tails are
   preserved.
4. **Structured twins**: keep the existing entry array empty, keep `count` at
   `0`, keep `total`, add `counts`, and serialize `summary: true` only when
   true. `SshSessionsResult`, `SshCommandsResult`, `SerialListPortsResult` and
   `SerialListOpenResult` gain the optional `counts` and `summary` fields;
   `sub_list` has no output schema and stays schema-free.
5. **Handlers** (`src/infra/mcp/tool_router.rs`): branch on
   `args.summary.unwrap_or(true)` in `ssh_sessions`, `ssh_commands`,
   `run_sub_list`, `run_list_ports` and `run_list_open`; rewrite the five
   descriptions with the default, the `summary=false` escape, when details are
   worth it and the O(1)-vs-O(N) cost sentence.
6. **Docs and suites**: `docs/API.md` per tool, `docs/MIGRATION.md` breaking
   entry, `CHANGELOG.md`, catalogue regeneration, and the Python updates in
   the list below.

## Tests and Suites That Assert the Old Default

They must either pass `summary=false` or move to the new keys; new cases cover
the summary default and the explicit detail call.

Rust unit tests:

- `src/infra/mcp/tool_router.rs::tests::list_sessions_request_defaults_match_todays_behaviour`
- `src/infra/mcp/tool_router.rs::tests::list_sessions_request_carries_both_flags`
- `src/infra/mcp/tool_router.rs::tests::ssh_sessions_description_documents_both_flags`
- `src/infra/mcp/args/connection.rs::tests::ssh_list_sessions_schema_emits_flag_defaults`
- `src/infra/mcp/args/connection.rs::tests::ssh_list_sessions_schema_emits_max_items_default`
- `src/infra/mcp/render/connection.rs::tests::sessions_warned_json_mirrors_render`
- `src/infra/mcp/render/connection.rs::tests::sessions_warned_render_handles_kill_severity`
- `src/infra/mcp/render/connection.rs::tests::sessions_warned_render_only_alerts_no_sessions`
- `src/infra/mcp/render/execute.rs::tests::commands_warned_render_appends_warn_line`
- `src/infra/mcp/render/execute.rs::tests::commands_warned_json_includes_array`
- `src/infra/mcp/render/subscription.rs::tests::list_render_emits_one_line_per_summary`
- `src/infra/mcp/render/subscription.rs::tests::list_structured_carries_array_of_subs`
- `src/infra/mcp/render/subscription.rs::tests::list_render_with_zero_subs_emits_zero_total`
- `tests/v5_smoke.rs::t11_list_sessions_includes_warn` (direct render call; keep the WARN under summary)
- `tests/v4_smoke.rs` tool-name list (verify unchanged)

Python suites:

- `scripts/test_stdio.py`: `test_stdio_connect_disconnect_roundtrip`,
  `test_stdio_list_sessions_detail_shape_keeps_probed_entries`,
  `test_stdio_list_sessions_default_summary_returns_counts_only`,
  `test_stdio_list_sessions_summary_returns_counts_only`,
  `test_stdio_list_sessions_probe_false_reports_unknown_health`,
  `test_stdio_list_sessions_summary_without_probe_counts_every_session`
- `scripts/test_http.py`: `test_connect_disconnect_roundtrip`,
  `test_list_sessions_detail_shape_keeps_probed_entries`,
  `test_list_sessions_default_summary_returns_counts_only`,
  `test_list_sessions_summary_returns_counts_only`,
  `test_list_sessions_probe_false_reports_unknown_health`,
  `test_list_sessions_summary_without_probe_counts_every_session`,
  `test_exec_output_poll_flow` (`ssh_commands` count)
- `scripts/test_v47_idempotency.py`: `test_ssh_list_commands_dual_channel`,
  `test_readonly_list_sessions_ignores_key`
- `scripts/test_v47_structured_content.py`: `test_ssh_list_sessions_dual_channel`,
  `test_ssh_list_commands_dual_channel`
- `scripts/test_v47_ssh_run.py`: the two listing assertions (session id in text)
- `scripts/test_v47_llm_workflows.py`: the four `ssh_sessions`/`ssh_commands`
  count assertions
- `scripts/test_v5_adversarial.py::test_sub_list_during_burst_churn`
- `scripts/chaos_v5_subscribe.py`: `_final_sanity` and the pause/resume sub id
  check
- `scripts/chaos_v47_subscribe.py`: GC liveness `count`
- `scripts/stress_subscribe.py`: liveness `count`
- `scripts/chaos_v47.py`: status-only checks (verify, likely unchanged)

## File Map

| File | Requirement |
| --- | --- |
| `src/infra/mcp/args/connection.rs`, `src/infra/mcp/args/execute.rs`, `src/infra/mcp/args/sub_list_args.rs`, `src/infra/mcp/args/serial_list_ports_args.rs`, `src/infra/mcp/args/serial_list_open_args.rs` | FR-001 |
| `src/application/list_sessions.rs`, `list_sessions_request.rs`, `list_sessions_outcome.rs`, `list_commands.rs`, `list_commands_request.rs`, `list_commands_outcome.rs`, `subscription_admin/list_subs_request.rs`, `subscription_admin/list_subs_outcome.rs`, `subscription_admin/query.rs` | FR-002..FR-006 |
| `src/infra/mcp/render/connection.rs`, `render/execute.rs`, `render/subscription.rs`, `render/serial.rs`, `ssh_sessions_result.rs`, `results.rs`, `serial_list_ports_result.rs`, `serial_list_open_result.rs` | FR-002..FR-006 |
| `src/infra/mcp/tool_router.rs` (handlers, descriptions, tests) | FR-001, FR-007 |
| `docs/API.md`, `docs/MIGRATION.md`, `CHANGELOG.md`, `docs/tool-catalog.json`, `docs/TOOL_CATALOG.md` | FR-008 |
| `scripts/test_*.py`, `scripts/chaos_*.py`, `scripts/stress_subscribe.py` | FR-008 |
| `doc/arch/adr/0023-...md`, `doc/arch/specs/features/default-bounded-summary-listings.feature`, this feature directory | FR-001..FR-009 |

## Constitution

- **P-04 Frozen wire** — the detail path stays byte-identical and the two
  exact-string render tests stay green; the default flip is carried by ADR
  0023.
- **P-05 Opt-in additions** — the only new wire surface is an argument and a
  `counts` key; no existing key is edited or removed.
- **D-11 Add, never rename** — `summary` keeps its name and meaning; the
  grouping data is added under `counts`.
- **P-06 Verified-change gate** — `make gates`, full `speckit verify` and
  `speckit validate` run before hand-off; no lint is silenced.
- **P-09 en-US** — every artifact, comment, description and test name is
  en-US.
- **D-12 Small changes** — one concern (bounded default listings) across five
  tools in one reviewable change.

## Proof

Per-tool summary render unit tests (size bound, key completeness, sum equals
`total`, deterministic order); schema-default tests for the four new
arguments; description assertions for all five; updated Python suites plus new
default-summary and explicit-detail cases; `make gates`; full `speckit verify`;
`speckit validate`.

## Rollback

Restore the five defaults to `false` and leave the new render paths in place;
the summary code becomes opt-in again. No data migration is involved.

## Open Decisions

Q-1 to Q-4 in `spec.md` are settled in the Clarifications section before
tasks: serial device-family key, serial label key, empty-array retention and
the probe interaction. ADR 0023 is accepted by the owner before any code.
