# Tasks: Rename The Adapter Test Names

## Task Breakdown

Program rules: ADR 0015. Renames only; body, attribute and runtime unchanged;
cited names residual by default; every renamed citation moves in the same
commit. Build rules: `CARGO_BUILD_JOBS=4`, dev profile, nextest only,
`make gates` per commit.

- [x] **T001 Census the adapter test names.**
  - **Files:** `plan.md` only.
  - **Requirements:** FR-001, I-1.
  - **Agent:** implement-lead.
  - **Do:** list every finding with citation status and decision; group by
    module.
  - **LSP:** `documentSymbol` per module.
  - **Check:** every adapter finding listed; validate green.

- [x] **T002 Rename the non-cited names by module group.**
  - **Files:** the modules the census marks rename.
  - **Requirements:** FR-002, I-2, I-4.
  - **Agent:** implement-lead.
  - **Do:** rename shorter; keep the body; split only on a clear win.
  - **LSP:** `documentSymbol`.
  - **Check:** tests pass; no new `no-abbreviation`/`name.vague`; `make gates`.

- [x] **T003 Requalify the cited renames and record residuals.**
  - **Files:** `plan.md`, the affected `.feature`/spec text.
  - **Requirements:** FR-003, I-3.
  - **Agent:** implement-lead.
  - **Do:** for each cited rename, update every citation in the same commit;
    record every residual with its reason.
  - **Check:** full `speckit verify` 0/0.

- [x] **T004 Prove the gate.**
  - **Files:** none.
  - **Requirements:** FR-004.
  - **Agent:** implement-lead.
  - **Do:** run `make dev && make tools-export-check` (no diff), full verify,
    validate twice; record the measured count. Missing feed has no new item.
  - **Runs:** 637 findings ported to the rule; 35 kept (15 unique), 602 residuals; adapters 637 -> 602; total 922 -> 887; `no-abbreviation` 693 and `name.vague` 16 unchanged; tests 2,465 unchanged. Gates green; catalogue unchanged; full verify 180/180; validate green.
  - **Check:** every command exits 0; no `#[allow]`/`#[expect]`.

- [x] **T005 Commit.**
  - **Files:** all of T001 to T004.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "test(adapters): rename long test names"`, commit.
  - **Commit:** pending.

## Dependencies

- T001 precedes T002; T003 follows T002; T004 follows T003; T005 follows.
- Slice 019 takes the non-adapter test names.
