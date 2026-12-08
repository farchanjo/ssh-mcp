# Tasks: Deepen The Nine Remaining Non Fake Module Pass Through

## Task Breakdown

One census, four commits, one rule. Every task that changes Rust uses the LSP
tool for symbols: `documentSymbol` before reading a file whole,
`workspaceSymbol` with a query, `findReferences` on every deleted method.

Rules for every task: no new `#[allow]`/`#[expect]` (ADR 0015); no behavior
or wire change; orderings stay (`Acquire` read, `Release` store); a test's
runtime flavor, worker count and `start_paused` do not change; a new sync
proof uses the `_sync` wrapper convention. Build rules: `CARGO_BUILD_JOBS=4`;
dev profile; no `-j`, no `--release`, no `nice`/`taskset`; nextest only.
Every task that changes code proves with `make gates` before the next starts.

- [x] **T001 Census the nine sites.**
  - **Files:** `plan.md` only.
  - **Requirements:** FR-001, I-1.
  - **Agent:** implement-lead.
  - **Do:** run `speckit validate --offline --full`; quote each of the nine
    lines; bisect each candidate function (comment, validate, restore) and
    write the confirmed list in `plan.md`. A candidate that is not flagged is
    an accepted residual with its reason.
  - **LSP:** `documentSymbol` on each of the seven files.
  - **Check:** the census names nine functions; `speckit validate --offline`
    still 18 pass-through findings.

- [x] **T002 One `RsyncSession::terminate`.**
  - **Files:** `src/domain/rsync.rs`, `src/application/rsync_sync.rs`.
  - **Requirements:** FR-002, I-2.
  - **Agent:** implement-lead.
  - **Do:** add `TerminalStatus { Completed, Failed, Cancelled }` and
    `From<TerminalStatus> for RsyncStatus`; add
    `terminate(&self, outcome: TerminalStatus)`; delete `complete`, `fail`,
    `cancel` and `force_terminal`, moving its CAS loop into `terminate`;
    update the four production call sites and the three tests.
  - **LSP:** `findReferences` on all three methods.
  - **Check:** the three terminal tests pass; `make gates`.

- [x] **T003 `forget_peer` returns a result; `drop_session` is inlined.**
  - **Files:** `src/adapters/capability/registry.rs`,
    `src/adapters/lifecycle/cascade.rs`,
    `src/adapters/subscription/legacy.rs`, `src/composition/fixtures.rs`.
  - **Requirements:** FR-003, I-2.
  - **Agent:** implement-lead.
  - **Do:** `forget_peer` returns `#[must_use] bool` from
    `remove(...).is_some()`; the tests assert `true`/`false`. Delete
    `drop_session` and inline `sessions.remove` at its three test callers.
  - **LSP:** `findReferences` on both methods.
  - **Check:** the cited tests pass; `make gates`.

- [x] **T004 Record the four residuals and add the sync proof.**
  - **Files:** `src/adapters/subscription/subscriber_lane.rs` only.
  - **Requirements:** FR-004, I-3.
  - **Agent:** implement-lead.
  - **Do:** keep `FakeClock::set`, `SshHandleRegistry::register`,
    `FlushState::mark_dirty` and `LaneState::set_inline_push` with their doc
    comments and orderings; add
    `inline_lane_counter_tracks_opt_in_and_close_sync` beside the async test
    using the 010 convention. `now_ms` and `handle_registry` stay untouched.
  - **LSP:** `findReferences` on `mark_dirty`, `set_inline_push`.
  - **Check:** the cited tests pass; `make gates`; `name.hard-to-describe`
    rises by exactly one.

- [x] **T005 Prove the gate and the retirement.**
  - **Files:** none.
  - **Requirements:** FR-005, FR-006.
  - **Agent:** implement-lead.
  - **Do:** run `make dev && make tools-export-check` (no diff), full
    unfiltered `speckit verify`, and `speckit validate --offline` twice.
    `module.pass-through` must fall 18 -> 13 (five retirements, four
    residuals, nine fakes); retired rules stay zero. Record both runs and the
    per-rule delta. Report every moved or renamed test.
  - **Runs:** five sites retired; repo `module.pass-through` 18 -> 13.
    Per-rule delta in touched files: pass-through -5,
    `name.hard-to-describe` +1 (the new `_sync` test name). `make gates` green;
    full `speckit verify` 162/162; `make tools-export-check` unchanged.
  - **Check:** every command exits 0; full verify 0 failed and 0 unbound; no
    `#[allow]`/`#[expect]` added.

- [x] **T006 Commit.**
  - **Files:** all of T001 to T005.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "refactor(adapters): deepen non-fake pass-through forwards"`, commit.
  - **Commit:** pending.

## Dependencies

- T001 precedes T002-T004.
- T002, T003 and T004 are independent.
- T005 follows the edits; T006 follows T005.
- The nine fakes are a follow-up feature.
