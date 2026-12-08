# Tasks: Re-Materialize The Windows Working Tree After Checkout

## Task Breakdown

CI only; no test rewrite; absolute in-worktree writes. Build rules: dev
profile, nextest only, `make gates`.

- [x] **T001 Add the Windows-only step.**
  - **Files:** `.github/workflows/ci.yml`.
  - **Requirements:** FR-001, I-1, I-2.
  - **Agent:** ops-lead.
  - **Do:** add the step after checkout in the Windows Build & test job:
    `git rm -r -q --cached .`, `git reset -q --hard HEAD`,
    `git status --porcelain`; gate `if: runner.os == 'Windows'`.
  - **Check:** the step is Windows-only; `git status --porcelain` is empty
    after it.

- [x] **T002 Prove Linux and the gate.**
  - **Files:** none.
  - **Requirements:** FR-002, I-3, I-4.
  - **Agent:** ops-lead.
  - **Do:** `make gates`, full `speckit verify`, catalogue check, validate
    twice; confirm only the workflow changed.
  - **Runs:** step is Windows-only in `build-test`; fails on non-empty porcelain; Quality/Release unaffected with reasons; YAML parses; local CRLF simulation 3,747/3,274 CR -> 0, needles match, failure branch exits 1; gates green; validate green. Real runner proved by the next CI run.
  - **Check:** every command green; no test changed.

- [x] **T003 Commit.**
  - **Files:** all of T001 to T002.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "ci(windows): re-materialize the checkout"`, commit.
  - **Commit:** pending.

## Dependencies

- T001 precedes T002; T003 follows.
- The next CI run proves the Windows integration and Python step.
