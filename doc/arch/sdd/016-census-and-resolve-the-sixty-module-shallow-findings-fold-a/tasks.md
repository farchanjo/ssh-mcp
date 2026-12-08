# Tasks: Census And Resolve The Sixty Module Shallow Findings Fold A

## Task Breakdown

Rules: no new `#[allow]`/`#[expect]` (ADR 0015); visibility-only widening is
not a fix; moves follow ADR 0014; a fold that creates a `one-type-per-file`
finding is recorded, not forced; a test keeps its name when it moves. Build
rules: `CARGO_BUILD_JOBS=4`, dev profile, nextest only, `make gates` per
commit.

- [x] **T001 Census all sixty modules.**
  - **Files:** `plan.md` only.
  - **Requirements:** FR-001, I-1.
  - **Agent:** implement-lead.
  - **Do:** for each module record line count, public item count and caller
    count; decide fold, widen or residual with the reason. Use `findReferences`
    for the caller count.
  - **LSP:** `workspaceSymbol` per public item; `findReferences`.
  - **Check:** sixty rows; the count is still 60.

- [x] **T002 Fold the private single-caller modules.**
  - **Files:** the modules the census marks fold and their callers.
  - **Requirements:** FR-002, I-2.
  - **Agent:** implement-lead.
  - **Do:** move the body into the caller; delete the module and its `mod`
    declaration; move its tests with their names. Record any new
    `one-type-per-file` finding for F-06.
  - **LSP:** `findReferences` on each item.
  - **Check:** the moved tests pass; `make gates`.

- [x] **T003 Widen for real callers.**
  - **Files:** the modules the census marks widen.
  - **Requirements:** FR-003, I-3.
  - **Agent:** implement-lead.
  - **Do:** expose only the used item; leave the rest private.
  - **LSP:** `findReferences` on the item.
  - **Check:** `make check`; `make gates`.

- [x] **T004 Record the residuals and prove the gate.**
  - **Files:** `plan.md`, the roadmap.
  - **Requirements:** FR-004, FR-005.
  - **Agent:** implement-lead.
  - **Do:** list every residual with its reason; run `make dev && make
    tools-export-check` (no diff), full `speckit verify`, and `speckit
    validate --offline` twice. Record the measured count. Report every moved
    or renamed test.
  - **Runs:** 21 decisions (6 folds, 16 residuals); `module.shallow` 60 -> 55; `special-general-mix` 0; `one-type-per-file` 110 -> 109 (retired `sftp/executor.rs` and `subscription/filter.rs`, new `notifier/rmcp_peer.rs:186`, F-06). No rule total rose. Gates green (2,728); catalogue unchanged; full verify 172/172; validate twice 55.
  - **Check:** full verify 0/0; no `#[allow]`/`#[expect]`; missing feed has no
    new corpus item.

- [x] **T005 Commit.**
  - **Files:** all of T001 to T004.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "refactor(corpus): resolve shallow modules"`, commit.
  - **Commit:** pending.

## Dependencies

- T001 precedes T002 and T003; T004 follows both; T005 follows T004.
