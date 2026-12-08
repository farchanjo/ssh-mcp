# Tasks: Census And Resolve The Nine Fake Adapter Module Pass Through

## Task Breakdown

Worked example and build rules: `doc/arch/sdd/014-deepen-the-nine-remaining-non-fake-module-pass-through/tasks.md`; this slice adds only the measured decisions.

- [x] **T001 Census the nine sites and decide each.**
  - **Files:** `plan.md` only.
  - **Requirements:** FR-001, FR-003, I-1, I-2.
  - **Agent:** implement-lead.
  - **Do:** run `speckit validate --offline --full`; bisect each candidate
    (comment, validate, restore); write the confirmed function per finding in
    `plan.md` with `consolidate` or `residual` and the reason. Consolidate
    only where one enum-taking method reads shorter at every call site.
  - **LSP:** `documentSymbol` on the three files.
  - **Check:** the census names nine functions; `speckit validate --offline`
    still 13 pass-through findings.

- [x] **T002 Apply the consolidations, if any.**
  - **Files:** the fake files the census names and their call sites.
  - **Requirements:** FR-002, I-2.
  - **Agent:** implement-lead.
  - **Do:** replace each justified pair with one method taking the outcome
    enum; update every call site and test. Leave an unjustified pair.
  - **LSP:** `findReferences` on every replaced method.
  - **Check:** the affected tests pass with their names; `make gates`.

- [x] **T003 Record the residuals and add the sync proofs.**
  - **Files:** the three fake test modules.
  - **Requirements:** FR-003, I-3.
  - **Agent:** implement-lead.
  - **Do:** list every residual with its reason in the plan; add
    `calls_log_records_connect_disconnect_and_health_sync`,
    `empty_queue_synthesises_default_outcome_sync` and
    `queued_upload_total_bytes_round_trips_into_entity_sync` beside their
    async tests.
  - **LSP:** none beyond the file symbols.
  - **Check:** the wrappers pass; `make gates`.

- [x] **T004 Prove the gate and the measured count.**
  - **Files:** none.
  - **Requirements:** FR-004, FR-005.
  - **Agent:** implement-lead.
  - **Do:** run `make dev && make tools-export-check` (no diff), full
    unfiltered `speckit verify`, and `speckit validate --offline` twice.
    Record the measured pass-through count and the retirements/residuals.
    Retired rules stay zero. Report every moved or renamed test.
  - **Runs:** `module.pass-through` 13 -> 13; per-rule delta 0; nine
    residuals recorded with call counts. `make gates` green (2,728 tests);
    full `speckit verify` 167/167; `make tools-export-check` unchanged;
    validate twice 13. Code diff: the three `_sync` wrappers only.
  - **Check:** every command exits 0; full verify 0 failed and 0 unbound; no
    `#[allow]`/`#[expect]` added.

- [x] **T005 Commit.** See `doc/arch/sdd/018-rename-the-long-or-underscore-heavy-test-names-in-the/tasks.md` for the commit task shape; message `test(adapters): resolve fake pass-through forwards`.

## Dependencies

- T001 precedes T002 and T003.
- T002 and T003 are independent.
- T004 follows both; T005 follows T004.

Program task rules and build rules: see `doc/arch/sdd/013-remove-the-eleven-module-pass-through-forwards-in-the-domain/tasks.md`.

Worked example for the task format: `doc/arch/sdd/018-rename-the-long-or-underscore-heavy-test-names-in-the/tasks.md`.
