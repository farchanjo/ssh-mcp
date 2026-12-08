# Tasks: Keep LF Line Endings In Every Checkout

## Task Breakdown

No test rewrite; repository metadata only; absolute in-worktree writes. Build
rules: dev profile, nextest only, `make gates`.

- [x] **T001 Add the attributes file.**
  - **Files:** `.gitattributes` (new), `doc/arch/speckit.toml`.
  - **Requirements:** FR-001, I-1, I-3.
  - **Agent:** ops-lead.
  - **Do:** `* text=auto eol=lf`; mark binaries under `assets/` and the test
    fixtures `binary`; add `.gitattributes` to the guard scope.
  - **Check:** `git ls-files --eol` shows no CRLF index entry.

- [x] **T002 Prove Linux and the gate.**
  - **Files:** none.
  - **Requirements:** FR-002, I-2, I-4.
  - **Agent:** ops-lead.
  - **Do:** `make gates`, full `speckit verify`, catalogue check, validate
    twice; confirm no content change on Linux.
  - **Runs:** 861 `i/lf w/lf`, 0 `i/crlf`; no renormalization; CI sets no `core.autocrlf` (runner global config); gates 2,469 / 2,732; catalogue unchanged; verify 212/212; validate green. Windows integration and the Python step are proved by the next CI run.
  - **Check:** every command green; `git diff --stat` shows only the two
    files.

- [x] **T003 Commit.**
  - **Files:** all of T001 to T002.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "chore(repo): keep LF line endings"`, commit.
  - **Commit:** pending.

## Dependencies

- T001 precedes T002; T003 follows.
- The next CI run proves the Windows integration and Python step.
