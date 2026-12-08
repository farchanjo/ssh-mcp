# Tasks: Flatten The Remaining No Else Findings Outside Rsync And Sftp

## Task Breakdown

Task rules and build rules: `doc/arch/sdd/023-flatten-the-no-else-findings-in-the-rsync-and-sftp-adapters/tasks.md`; this slice adds the focused suites.

- [x] **T001 Commit the census.**
  - **Files:** `plan.md` only.
  - **Requirements:** FR-001, I-1.
  - **Agent:** implement-lead.
  - **Do:** record file, line, decision and residual class for all 85.
  - **LSP:** `documentSymbol`.
  - **Check:** 85 rows; validate green.

- [x] **T002 Flatten by area.**
  - **Files:** the files the census marks flatten.
  - **Requirements:** FR-002, I-2, I-4.
  - **Agent:** implement-lead.
  - **Do:** early return, guard, `let ... else` or `match`; keep behavior and
    error mapping; record residuals with their class.
  - **Check:** focused suites pass; `branch.else` does not rise; `make gates`.

- [x] **T003 Full proof.**
  - **Files:** none.
  - **Requirements:** FR-003, I-3, I-5.
  - **Agent:** implement-lead.
  - **Do:** run the full proof set and focused suites; record per-rule totals.
    Missing feed has no new item; requalify any moved test citation.
  - **Runs:** 42 flattened, 43 residuals (R1 32, R2 6, R3 1, R4 2, test 1, macro 1); no-else 120 -> 78; retired rules unchanged; allow/expect 175 = master; gates green (2,465 / 2,728); Windows 16 = master; doc at baseline; catalogue unchanged; verify 202/202; focused 360/395/310/105; smoke 12/12/9; validate green.
  - **Check:** every command exits 0; no retired rule rose.

- [x] **T004 Commit.**
  - **Files:** all of T001 to T003.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "refactor(infra): flatten remaining else branches"`, commit.
  - **Commit:** pending.

## Dependencies

- T001 precedes T002; T003 follows T002; T004 follows.
