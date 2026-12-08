# Tasks: Run Only The Platform-Neutral Python MCP Subset On Windows

## Task Breakdown

Scripts and CI doc only; no Rust; absolute in-worktree writes. Build rules:
dev profile, `make gates`.

- [x] **T001 Add the Windows collection hook.**
  - **Files:** `scripts/conftest.py`.
  - **Requirements:** FR-001, I-3.
  - **Agent:** ops-lead.
  - **Do:** skip `ssh_target`/`local_sshd` items on win32 without
    `SSH_MCP_TEST_TARGET`, with the stated reason.
  - **Check:** Windows collection is 26 run / 93 skip.

- [x] **T002 Fail the spawn fast.**
  - **Files:** `scripts/helpers/local_sshd.py`.
  - **Requirements:** FR-002, I-4.
  - **Agent:** ops-lead.
  - **Do:** catch the Popen failure, send the error, exit 127, close the
    channel.
  - **Check:** the failure path returns in milliseconds.

- [x] **T003 Fix the docstrings and document the subset.**
  - **Files:** `scripts/test_http.py`, `scripts/helpers/fixtures.py`,
    `CI.md`.
  - **Requirements:** FR-003.
  - **Agent:** ops-lead.
  - **Do:** state the real skip rule; document the Windows subset.
  - **Check:** the docstrings match the hook.

- [x] **T004 Prove Linux and the gate.**
  - **Files:** none.
  - **Requirements:** FR-004, I-1, I-2.
  - **Agent:** ops-lead.
  - **Do:** Linux/macOS collect 119 with the same results; `make gates`,
    full `speckit verify`, catalogue check, validate twice; confirm no Rust
    diff.
  - **Runs:** Linux 119/119; Windows simulation 26 passed / 93 skipped with the reason, 119 when target set; spawn failure 0.55 s vs 10.59 s; gates 2,732; validate ok. Real runner proved by the next CI run.
  - **Check:** every command green.

- [x] **T005 Commit.**
  - **Files:** all of T001 to T004.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "test(windows): run the neutral MCP subset"`, commit.
  - **Commit:** pending.

## Dependencies

- T001-T003 are independent; T004 follows; T005 follows T004.
- The next CI run proves the Windows 26/93.
