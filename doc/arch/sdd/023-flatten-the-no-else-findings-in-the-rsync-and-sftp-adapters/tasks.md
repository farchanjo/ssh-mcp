# Tasks: Flatten The No Else Findings In The Rsync And Sftp Adapters

## Task Breakdown

Program: ADR 0015. Census first; no widening; no new `allow`/`expect`; watch
`branch.else`; absolute in-worktree writes. Build rules: `CARGO_BUILD_JOBS=4`,
dev profile, nextest only, `make gates`.

- [x] **T001 Commit the census.**
  - **Files:** `plan.md` only.
  - **Requirements:** FR-001, I-1.
  - **Agent:** implement-lead.
  - **Do:** record file, line, decision, form or reason class for all 72.
  - **LSP:** `documentSymbol`.
  - **Check:** 72 rows; validate green.

- [x] **T002 Flatten the rsync sites.**
  - **Files:** the rsync files the census marks flatten.
  - **Requirements:** FR-002, I-2, I-4.
  - **Agent:** implement-lead.
  - **Do:** early return, guard, `let ... else` or `match`; keep behavior and
    error mapping; record residuals with their class.
  - **Check:** tests pass; `branch.else` does not rise; `make gates`.

- [x] **T003 Flatten the sftp sites.**
  - **Files:** the sftp files the census marks flatten.
  - **Requirements:** FR-002, I-2, I-4.
  - **Agent:** implement-lead.
  - **Do:** as T002.
  - **Check:** tests pass; `branch.else` does not rise; `make gates`.

- [x] **T004 Full proof.**
  - **Files:** none.
  - **Requirements:** FR-003, I-3, I-5.
  - **Agent:** implement-lead.
  - **Do:** run the full proof set; record per-rule totals. Missing feed has
    no new item; requalify any moved test citation.
  - **Runs:** 37 changed (rsync 24, sftp 13), 35 residuals (R1 19, R2 10, R3 4, R4 2); no-else 157 -> 120; branch.else 0; retired rules unchanged; gates green (2,465 / 2,728); Windows 16 = master; doc 86 = master; allow/expect 173 = master; catalogue unchanged; verify 199/199; focused suites 311/178/16/9; validate green.
  - **Check:** every command exits 0; no retired rule rose.

- [x] **T005 Commit.**
  - **Files:** all of T001 to T004.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "refactor(adapters): flatten else branches"`, commit.
  - **Commit:** pending.

## Dependencies

- T001 precedes T002 and T003; T004 follows both; T005 follows.
- Slice 024 takes the remaining areas.
