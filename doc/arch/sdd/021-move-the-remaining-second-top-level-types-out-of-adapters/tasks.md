# Tasks: Move The Remaining Second Top Level Types Out Of Adapters, Infra, Embed And Composition

## Task Breakdown

Program rules: ADR 0015; moves: ADR 0014. Census first; no widening; full
`crate::` paths; no `pub use`; tests keep names and bodies. Build rules:
`CARGO_BUILD_JOBS=4`, dev profile, nextest only, `make gates`.

- [x] **T001 Commit the census.**
  - **Files:** `plan.md` only.
  - **Requirements:** FR-001, I-1.
  - **Agent:** implement-lead.
  - **Do:** record file, types, visibility, caller count and decision for all
    59; run `findReferences` for the counts.
  - **LSP:** `documentSymbol`; `findReferences`.
  - **Check:** 59 rows; validate green.

- [x] **T002 Move the types by area.**
  - **Files:** the files the census marks move and their `mod.rs`.
  - **Requirements:** FR-002, I-2, I-3.
  - **Agent:** implement-lead.
  - **Do:** move each type to its own file; declare it; full imports; tests
    move with names and bodies. Diff each moved body and doc comment against
    master; keep `port_forward` attributes attached.
  - **LSP:** `findReferences` per type.
  - **Check:** `cargo check --no-default-features` lib and all-targets clean;
    `make gates`.

- [x] **T003 Record residuals and requalify citations.**
  - **Files:** `plan.md`, the roadmap, the affected `.feature`/spec text.
  - **Requirements:** FR-003, I-4, I-6.
  - **Agent:** implement-lead.
  - **Do:** record every residual and every new `module.shallow` with its
    extracting file; requalify every moved test citation.
  - **Check:** full `speckit verify` 0/0; no retired rule rose.

- [x] **T004 Full proof.**
  - **Files:** none.
  - **Requirements:** FR-004.
  - **Agent:** implement-lead.
  - **Do:** gate, no-default-features both targets, doc warnings against
    baseline, catalogue check, full verify, validate twice; record per-rule
    before/after. Missing feed has no new item.
  - **Runs:** 90 moves / 90 modules; 54 residual files (50 slice + 4 slice-1); one-type 63 -> 54; 7 doc-link residuals in results.rs; allow/expect 175 = master; shallow 60 -> 68 (8 new, 1 retired, list in census); pass-through 13; switch 0; mix 0. Gates green (2,465 / 2,728); no-default-features lib and all-targets clean; doc 85 vs baseline 87; Windows 16 errors within master's 17; allow/expect 175 = master; catalogue unchanged; full verify 192/192; validate green. Record test now checks `want_hex` by content, not line 500/501; no citation needed changing.
  - **Check:** every command exits 0; no `#[allow]`/`#[expect]`.

- [x] **T005 Commit.**
  - **Files:** all of T001 to T004, plus the CHANGELOG `[Unreleased]` line
    (docs-lead).
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "refactor(adapters): move remaining second types"`, commit.
  - **Commit:** pending.

## Dependencies

- T001 precedes T002; T003 follows T002; T004 follows T003; T005 follows.
