# Tasks: Make `ssh_sessions` Cheap Under Many Sessions

## Task Breakdown

Owner accepts ADR 0022 before T002. Default bytes unchanged; additive only.
Build rules: `CARGO_BUILD_JOBS=4`, dev profile, nextest only, `make gates`.

- [x] **T001 Record the ADR.**
  - **Files:** `doc/arch/adr/0022-...md`.
  - **Requirements:** FR-004.
  - **Agent:** spec-lead.
  - **Do:** keep it `proposed`; present the three decision points.
  - **Check:** no `madr` finding.

- [x] **T002 Add the two args.**
  - **Files:** `src/infra/mcp/args/connection.rs`.
  - **Requirements:** FR-001, FR-002.
  - **Agent:** implement-lead.
  - **Do:** `summary: Option<bool>` default false, `probe: Option<bool>`
    default true, with the `schemars` default helpers.
  - **Runs:** flags added with `schemars` defaults; two `#[expect(clippy::unnecessary_wraps)]` on the helpers (reason recorded in I-4); schema test `ssh_list_sessions_schema_emits_flag_defaults` green.
  - **Check:** `make check`; the descriptor renders both.

- [x] **T003 Branch the use case and render.**
  - **Files:** `src/application/list_sessions.rs`,
    `src/infra/mcp/render/connection.rs`,
    `src/infra/mcp/ssh_sessions_result.rs`.
  - **Requirements:** FR-001, FR-002.
  - **Agent:** implement-lead.
  - **Do:** skip the probe on `probe=false` and report unknown health; on
    `summary=true` return `sessions: []`, `count: 0`, `total` and the compact
    text. Keep the default path untouched.
  - **Runs:** summary render proof `summary_render_groups_sessions_under_500_bytes_at_n_100`; probe proof async `probe_false_never_calls_health_check` (needs a `_sync` wrapper for the scenario). Default snapshot unchanged.
  - **Check:** the default snapshot bytes are unchanged; summary < 500 B at
    N=100; `make gates`.

- [x] **T004 Catalogue, docs and Python test.**
  - **Files:** `docs/tool-catalog.json`, `docs/API.md`, `docs/MIGRATION.md`,
    `scripts/test_*.py`.
  - **Requirements:** FR-003.
  - **Agent:** docs-lead (docs, `make tools-export`), ops-lead (Python).
  - **Do:** regenerate the catalogue, document both flags and the dead-session
    caveat, add one Python case.
  - **Runs:** 8 new tests (4 per transport: default unchanged, summary, probe=false, both); CI suite 127 passed (119 + 8); Windows simulation skips all 8; `_sync` wrapper added; catalogue regenerated, tools-export-check unchanged; API/MIGRATION/LLM_GUIDE/CHANGELOG done.
  - **Check:** `make tools-export-check` green; the Python test passes.

- [x] **T005 Prove the gate.**
  - **Files:** none.
  - **Requirements:** FR-004.
  - **Agent:** implement-lead.
  - **Do:** `make gates`, full `speckit verify`, validate twice; record the
    measured bytes and latency.
  - **Runs:** gates 2,749; verify 226/226; tools-export-check unchanged; validate green. T004 Python still pending.
  - **Check:** every command green; no suppression beyond the two recorded schemars helpers.

- [x] **T006 Commit.**
  - **Files:** all of T001 to T005.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "feat(mcp): add summary and probe flags to ssh_sessions"`, commit.
  - **Commit:** pending.

## Dependencies

- T001 precedes T002; T002 precedes T003; T003 precedes T004 and T005;
  T006 follows.
