# Tasks: Default Bounded Summary Listings

## Task Breakdown

ADR 0023 is accepted; detail bytes stay identical and the default flips.
Build rules: `CARGO_BUILD_JOBS=4`, dev profile, nextest only, `make gates`.
Roles split by scope: implement-lead owns `src/**` and `tests/**`, docs-lead
owns `docs/**` and the root documents, ops-lead owns `scripts/**`, spec-lead
owns the corpus artifacts.

- [x] **T001 Record the decision and the scenarios.**
  - **Files:** `doc/arch/adr/0023-default-bounded-summary-listings.md`,
    `doc/arch/specs/features/default-bounded-summary-listings.feature`,
    `doc/arch/adr/0022-...md` (refinement note),
    `doc/arch/sdd/032-default-bounded-summary-listings/`.
  - **Requirements:** FR-001..FR-009.
  - **Agent:** spec-lead.
  - **Do:** keep the ADR `accepted`, one scenario per FR tagged `@planned`,
    and the ADR 0022 refinement pointing at 0023.
  - **Check:** `speckit validate` green; no `madr` finding.

- [x] **T002 Add the five `summary` arguments.**
  - **Files:** `src/infra/mcp/args/connection.rs`,
    `src/infra/mcp/args/execute.rs`, `src/infra/mcp/args/sub_list_args.rs`,
    `src/infra/mcp/args/serial_list_ports_args.rs`,
    `src/infra/mcp/args/serial_list_open_args.rs`.
  - **Requirements:** FR-001.
  - **Agent:** implement-lead.
  - **Do:** `summary: Option<bool>` with a `schemars` default of `true`; flip
    `default_summary` in `connection.rs`; re-check the two serial structs'
    `empty_structs_with_brackets` allowance; add the schema-default test for
    all five.
  - **Runs:** five `summary: Option<bool>` args added with `#[schemars(default
    = "default_summary")]`; `default_summary` flipped to `true`; the serial
    `empty_structs_with_brackets` allowance re-checked;
    `summary_defaults_to_true_on_all_five_args` green; `make gates` green
    (fmt and dev clippy clean).
  - **Check:** `make check`; each schema declares `summary` default `true`.

- [x] **T003 Compute counts in the application layer.**
  - **Files:** `src/application/list_sessions.rs`,
    `list_sessions_request.rs`, `list_sessions_outcome.rs`,
    `list_commands.rs`, `list_commands_request.rs`,
    `list_commands_outcome.rs`, `subscription_admin/list_subs_request.rs`,
    `subscription_admin/list_subs_outcome.rs`, `subscription_admin/query.rs`.
  - **Requirements:** FR-002..FR-006.
  - **Agent:** implement-lead.
  - **Do:** add a `summary` flag to the commands and subscriptions requests;
    compute counts over the full filtered set before `max_items` truncation;
    return counts plus `total` with an empty entry vector under summary. Use
    fixed fields for closed enums and `BTreeMap` for open keys. Sessions keep
    the probe unless `probe=false`.
  - **Runs:** counts computed over the full filtered set before `max_items`;
    fixed fields for closed enums and `BTreeMap` for open keys; `summary`
    added to the commands and subscriptions requests; detail path unchanged
    (`speckit verify` 0 failed).
  - **Check:** counts sum to `total`; the detail path is unchanged.

- [x] **T004 Render the summary text and structured twin.**
  - **Files:** `src/infra/mcp/render/connection.rs`, `render/execute.rs`,
    `render/subscription.rs`, `render/serial.rs`,
    `src/infra/mcp/ssh_sessions_result.rs`, `src/infra/mcp/results.rs`,
    `src/infra/mcp/serial_list_ports_result.rs`,
    `src/infra/mcp/serial_list_open_result.rs`.
  - **Requirements:** FR-002..FR-006.
  - **Agent:** implement-lead.
  - **Do:** emit `TOTAL`/`SUBS_TOTAL`, the `BY_*` lines, `counts`, an empty
    entry array, `count: 0`, `total` and `summary: true`; keep `WARN:` and
    `NEXT:`; sort keys deterministically; add one render unit test per tool
    (size bound, key completeness, sum, order).
  - **Runs:** `TOTAL`/`SUBS_TOTAL` and the `BY_*` lines render in
    deterministic order with an empty entry array, `count: 0`, `total` and
    `summary: true`; `WARN:` and `NEXT:` preserved; the five render proofs
    (`summary_render_groups_sessions_under_500_bytes_at_n_100`,
    `commands_summary_names_all_statuses`, `list_summary_groups_scheme_and_state`,
    `serial_active_summary_groups_baud_and_label`,
    `serial_scan_summary_groups_device_family`) green.
  - **Check:** `make check`; the five render tests pass.

- [x] **T005 Branch the five handlers and rewrite the descriptions.**
  - **Files:** `src/infra/mcp/tool_router.rs`.
  - **Requirements:** FR-001, FR-007.
  - **Agent:** implement-lead.
  - **Do:** branch on `args.summary.unwrap_or(true)` in `ssh_sessions`,
    `ssh_commands`, `run_sub_list`, `run_list_ports` and `run_list_open`;
    state the default, the `summary=false` escape, when details are worth it
    and the cost difference in each description and field doc.
  - **Runs:** the five handlers branch on `args.summary.unwrap_or(true)`;
    descriptions and field docs state the default, the `summary=false` escape
    and the cost difference; `all_five_descriptions_document_summary_default`
    green.
  - **Check:** the descriptor test finds all three sentences in all five.

- [x] **T006 Update the Rust tests that assert the old default.**
  - **Files:** `src/infra/mcp/tool_router.rs` (tests),
    `src/infra/mcp/args/connection.rs` (tests),
    `src/infra/mcp/render/connection.rs` (tests),
    `src/infra/mcp/render/execute.rs` (tests),
    `src/infra/mcp/render/subscription.rs` (tests), `tests/v5_smoke.rs`.
  - **Requirements:** FR-001..FR-003, FR-009.
  - **Agent:** implement-lead.
  - **Do:** move every assertion listed in `plan.md` to the new default or
    pass `summary=false`; keep `t11_list_sessions_includes_warn` proving the
    WARN tail under summary; keep the snapshot suites green.
  - **Runs:** every listed assertion moved to the new default or to
    `summary=false`; `t11_list_sessions_includes_warn` keeps the WARN tail;
    lib and integration suites green inside `make gates` (2,774/2,774
    integration); snapshot suites green (`snapshot_suites_stay_green`).
  - **Check:** `make test`; `cargo nextest run --tests --features test-fixtures`.

- [x] **T007 Update the product documentation and the catalogue.**
  - **Files:** `docs/API.md`, `docs/MIGRATION.md`, `CHANGELOG.md`,
    `docs/TOOL_CATALOG.md`, `docs/tool-catalog.json`.
  - **Requirements:** FR-008.
  - **Agent:** docs-lead.
  - **Do:** document `summary` on the five tools with the default and the
    `summary=false` recipe, add the breaking-change migration entry, and
    regenerate the catalogue with `make dev && make tools-export` after T005.
  - **Runs:** `docs/API.md`, `docs/MIGRATION.md`, `CHANGELOG.md` and
    `docs/LLM_GUIDE.md` updated; catalogue regenerated;
    `make tools-export-check` unchanged; `docs_and_catalogue_carry_summary`
    green.
  - **Check:** `make tools-export-check` green; the migration entry names the
    major bump.

- [x] **T008 Update and extend the Python suites.**
  - **Files:** `scripts/test_stdio.py`, `scripts/test_http.py`,
    `scripts/test_v47_idempotency.py`,
    `scripts/test_v47_structured_content.py`, `scripts/test_v47_ssh_run.py`,
    `scripts/test_v47_llm_workflows.py`,
    `scripts/test_v5_adversarial.py`, `scripts/chaos_v5_subscribe.py`,
    `scripts/chaos_v47_subscribe.py`, `scripts/stress_subscribe.py`.
  - **Requirements:** FR-008, FR-009.
  - **Agent:** ops-lead.
  - **Do:** pass `summary=false` where the old entry shape is asserted, keep
    the status-only checks, and add a default-summary case plus an explicit
    detail case per transport; keep the Windows-neutral subset neutral.
  - **Runs:** stdio/http 38 passed, v47 suites 55 passed, adversarial/chaos
    70 passed after a fix, the remaining CI suites 67 passed, stress liveness
    ok.
  - **Check:** the project `.venv` suites pass.

- [x] **T009 Prove the gate.**
  - **Files:** none.
  - **Requirements:** FR-009.
  - **Agent:** implement-lead.
  - **Do:** `make gates`, full `speckit verify`, `speckit validate`; record
    the summary byte size at N=100 and the detail diff.
  - **Runs:** `make gates` green (2,774/2,774 integration, fmt and dev clippy
    clean); `speckit verify --filter default-bounded-summary-listings` 9
    passed, 0 failed, 0 unbound; `speckit validate` green; the `ssh_sessions`
    summary at N=100 measures 311 bytes.
  - **Check:** every command green; no new allowance.

- [ ] **T010 Commit.**
  - **Files:** all of T001 to T009.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "feat(mcp): default listing tools to summaries"`, commit. Record a
    separate earlier commit `fix(scripts): repair chaos_v5_subscribe after v6
    renames` for the pre-existing `scripts/chaos_v5_subscribe.py` repair
    (D-12).
  - **Commit:** pending.
  - deferred: the owner runs the commit after the parallel review and the
    main session verification.

## Dependencies

- T001 precedes T002; T002 precedes T003; T003 precedes T004; T004 precedes
  T005; T005 precedes T006, T007 and T008; T009 follows them; T010 follows.
