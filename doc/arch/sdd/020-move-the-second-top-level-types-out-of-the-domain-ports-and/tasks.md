# Tasks: Move The Second Top Level Types Out Of Domain, Ports And Application

## Task Breakdown

Program rules: ADR 0015; moves: ADR 0014. No widening; full `crate::` paths;
no `pub use`; tests keep their names. Build rules: `CARGO_BUILD_JOBS=4`, dev
profile, nextest only, `make gates`.

- [x] **T001 Census the 50 files.**
  - **Files:** `plan.md` only.
  - **Requirements:** FR-001, I-1.
  - **Agent:** implement-lead.
  - **Do:** record the types, visibility, caller count and decision per file.
  - **LSP:** `documentSymbol`; `findReferences`.
  - **Check:** 50 rows; validate green.

- [x] **T002 Move the types by layer.**
  - **Files:** the files the census marks move and their `mod.rs`.
  - **Requirements:** FR-002, I-2, I-3.
  - **Agent:** implement-lead.
  - **Do:** move each type to its own file; declare it; update imports to the
    full path; move tests with their names. Record a new `module.shallow` or
    `special-general-mix` finding if one appears.
  - **LSP:** `findReferences` per type.
  - **Check:** tests pass; `make gates`.

- [x] **T003 Record residuals and requalify citations.**
  - **Files:** `plan.md`, the roadmap, the affected `.feature`/spec text.
  - **Requirements:** FR-003, I-4, I-6.
  - **Agent:** implement-lead.
  - **Do:** record every residual with its reason; requalify every citation
    of a moved test.
  - **Check:** full `speckit verify` 0/0; no retired rule rose.

- [x] **T004 Prove the gate.**
  - **Files:** none.
  - **Requirements:** FR-004.
  - **Agent:** implement-lead.
  - **Do:** run `make dev && make tools-export-check` (no diff), full verify,
    validate twice; record the per-rule delta. Missing feed has no new item.
  - **Runs:** 50 files -> 4 residuals; 135 new modules; one-type 109 -> 63 (slice 50 -> 4); shallow 56 -> 61 (7 created, 2 retired, recorded); special 0; pass-through 19 -> 19; 69 tests moved with names unchanged, all citations resolve. Gates green (2,465 / 2,728); catalogue unchanged; full verify 188/188; validate green.
  - **Check:** every command exits 0; no `#[allow]`/`#[expect]`.

- [x] **T005 Commit.**
  - **Files:** all of T001 to T004.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "refactor(domain): move second types to their own files"`, commit.
  - **Commit:** pending.

## Dependencies

- T001 precedes T002; T003 follows T002; T004 follows T003; T005 follows.
- Slice 021 takes the adapter/infra/embed/composition files.
