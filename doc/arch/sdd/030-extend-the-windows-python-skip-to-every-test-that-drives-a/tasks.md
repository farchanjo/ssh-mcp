# Tasks: Extend The Windows Python Skip To Every Local-SSHD Shell Test

## Task Breakdown

Scripts and CI doc only; no Rust; absolute in-worktree writes. Build rules:
dev profile, `make gates`.

- [x] **T001 Cover every local_sshd shell test.**
  - **Files:** `scripts/conftest.py`, `pytest.ini` if a marker,
    `scripts/test_v47_llm_workflows.py` and any sibling.
  - **Requirements:** FR-001, I-3.
  - **Agent:** ops-lead.
  - **Do:** prefer fixture closure; add an explicit `posix_shell` marker only
    where closure cannot reach. Cover `test_w15` and every indirect shell
    user.
  - **Check:** Windows simulation 25 passed / 94 skipped / 0 failed.

- [x] **T002 Justify the selected subset.**
  - **Files:** `plan.md`.
  - **Requirements:** FR-002.
  - **Agent:** ops-lead.
  - **Do:** list the 25 Windows-selected tests with why each is neutral.
  - **Check:** no selected test spawns a shell.

- [x] **T003 Prove Linux and the gate.**
  - **Files:** none.
  - **Requirements:** FR-003, I-1, I-2.
  - **Agent:** ops-lead.
  - **Do:** Linux/macOS 119 with the same results; `make gates`, full
    `speckit verify`, catalogue check, validate twice; confirm no Rust diff.
  - **Runs:** Windows simulation 25 passed / 94 skipped; Linux 119 passed; gates 2,732; verify 222/222; validate green. Route `test_v47_llm_workflows.py:1301` plus `test_v47_initial_buffer.py` and 12 `local_fx` tests marked; real runner proved by the next CI run.
  - **Check:** every command green.

- [x] **T004 Commit.**
  - **Files:** all of T001 to T003.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "test(windows): cover every local_sshd shell test"`, commit.
  - **Commit:** pending.

## Dependencies

- T001 precedes T002 and T003; T004 follows.
- The next CI run proves the real Windows runner.
