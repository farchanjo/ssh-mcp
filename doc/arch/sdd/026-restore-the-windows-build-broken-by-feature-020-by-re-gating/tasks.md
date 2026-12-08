# Tasks: Restore The Windows Build Broken By Feature 020

## Task Breakdown

No new `allow`/`expect`; unix behavior unchanged; absolute in-worktree writes.
Build rules: `CARGO_BUILD_JOBS=4`, dev profile, nextest only, `make gates`.

- [x] **T001 Restore the cfg gates.**
  - **Files:** `src/adapters/ssh/internal/auth/chain.rs`,
    `src/embed/signals.rs`, `src/adapters/rsync/wire/flist.rs`,
    `src/adapters/rsync/wire/receiver.rs`.
  - **Requirements:** FR-001, I-1.
  - **Agent:** implement-lead.
  - **Do:** apply the nine gate moves; unix behavior unchanged; note the auth
    file for the MAINTAINERS acknowledgement.
  - **Check:** Windows type-check lib and all-targets compile; `make gates`.

- [x] **T002 Fix the six Windows-only lints.**
  - **Files:** the `flist.rs`/`receiver.rs`/`agent_auth.rs` sites.
  - **Requirements:** FR-002, I-2.
  - **Agent:** implement-lead.
  - **Do:** `const` where possible; `std::future::ready` or drop `async` for
    `create_symlink`; full path for `absolute_paths`. Name any exception.
  - **Check:** Windows clippy `-D warnings` clean.

- [x] **T003 Prove both platforms and CI.**
  - **Files:** none (CI by ops-lead).
  - **Requirements:** FR-003, FR-004.
  - **Agent:** implement-lead (ops-lead for CI).
  - **Do:** run the Windows check/clippy, Linux gates, full verify, catalogue
    check, validate twice; ops-lead resolves `python3` in the workflow.
  - **Runs:** Windows check lib and all-targets/all-features 0 errors; Windows clippy `-D warnings` clean; Linux gates 2,732 green; all-features/no-default/e2e-vm green; catalogue unchanged; verify 209/209; allow/expect 169 = master (src); five extra unix-only test imports gated; two pre-existing all-features clippy lints fixed; CI Python step platform-aware. Open: all-targets clippy red from 1,048 `forbidden_lint_groups` (pre-existing, `continue-on-error`); macOS blocked by cmake; MAINTAINERS acknowledgement requested.
  - **Check:** every command exits 0; no new suppression.

- [x] **T004 Commit.**
  - **Files:** all of T001 to T003.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "fix(build): restore the Windows cfg gates"`, commit.
  - **Commit:** pending.

## Dependencies

- T001 precedes T002; T003 follows both; T004 follows.
