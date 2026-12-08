# Tasks: Census And Rename The Production Names

## Task Breakdown

Program rules: ADR 0015; policy: ADR 0021. No suppression; wire names stay; a
new name is not an abbreviation or a vague word; every renamed citation moves
in the same commit. Build rules: `CARGO_BUILD_JOBS=4`, dev profile, nextest
only, `make gates` per commit.

- [x] **T001 Census the production findings.**
  - **Files:** `plan.md` only.
  - **Requirements:** FR-001, I-1.
  - **Agent:** implement-lead.
  - **Do:** list every production finding with kind, wire reach and decision;
    run a rename experiment to confirm the detector class.
  - **LSP:** `workspaceSymbol` per name; `findReferences`.
  - **Check:** every production finding is listed; validate green.

- [x] **T002 Rename the non-wire names by layer.**
  - **Files:** the files the census marks rename.
  - **Requirements:** FR-002, I-2, I-4.
  - **Agent:** implement-lead.
  - **Do:** rename shorter with `findReferences`; update call sites; keep the
    behavior. Split a compound function only on a clear win.
  - **LSP:** `findReferences` per rename; `documentSymbol`.
  - **Check:** the tests pass; no new `no-abbreviation`/`name.vague`; `make
    gates`.

- [x] **T003 Record the residuals and requalify citations.**
  - **Files:** `plan.md`, the roadmap, the affected `.feature`/spec text.
  - **Requirements:** FR-003, I-3, I-5.
  - **Agent:** implement-lead.
  - **Do:** record each wire name and kept compound with its reason; requalify
    every citation of a renamed test.
  - **Check:** full `speckit verify` 0/0.

- [x] **T004 Prove the gate.**
  - **Files:** none.
  - **Requirements:** FR-004.
  - **Agent:** implement-lead.
  - **Do:** run `make dev && make tools-export-check` (no diff), full verify,
    validate twice; record the measured count. Missing feed has no new item.
  - **Runs:** 361 rows (350 renames, 11 residuals); production 351 -> 11; total 1,279 -> 920; `no-abbreviation`/`name.vague` unchanged. Gates green; catalogue unchanged; full verify 176/176; validate green.
  - **Check:** every command exits 0; no `#[allow]`/`#[expect]`.

- [x] **T005 Commit.**
  - **Files:** all of T001 to T004.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "refactor(names): rename production names"`, commit.
  - **Commit:** pending.

## Dependencies

- T001 precedes T002; T003 follows T002; T004 follows T003; T005 follows.
- Slice 018 takes the remaining test names.
