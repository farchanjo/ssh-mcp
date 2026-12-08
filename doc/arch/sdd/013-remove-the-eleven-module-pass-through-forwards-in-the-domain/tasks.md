# Tasks: Remove The Eleven Module Pass Through Forwards In The Domain

## Task Breakdown

Three files, three commits, one rule. Every task that changes Rust uses the
LSP tool for symbols: `documentSymbol` before reading a file whole,
`workspaceSymbol` with a query, `findReferences` on every deleted method.

Rules for every task: no new `#[allow]`/`#[expect]` (ADR 0015); no behavior
or wire change; the atomic ordering stays (`Release` for the planner totals,
`AcqRel` for the record helpers); production imports are full `crate::` paths
(D-06). Build rules: `CARGO_BUILD_JOBS=4`; dev profile; no `-j`, no
`--release`, no `nice`/`taskset`; nextest is the only runner. Every task that
changes code proves with `make gates` before the next task starts.

- [x] **T001 Inline the `RsyncSession` forwards.**
  - **Files:** `src/domain/rsync.rs`, `src/application/rsync_sync.rs`,
    `src/adapters/repo/dashmap/rsync.rs`.
  - **Requirements:** FR-001, I-1, I-2, I-3.
  - **Agent:** implement-lead.
  - **Do:** add `FileOutcome` and the two deep methods `plan_totals(files,
    bytes)` (two `Release` stores) and `record(FileOutcome)` (`AcqRel` in a
    three-arm match); delete `with_files_total`, `with_bytes_total`,
    `record_file_deleted` and `record_file_failed`; fold `record_file_done`
    into `FileOutcome::Done`; rewrite the call sites and tests. Keep the
    `id`/`session_id` accessors and the atomics private; keep `status`,
    `snapshot`, `transition` and the residual `complete`, `fail`, `cancel`
    (F-03b) and `force_terminal`.
  - **LSP:** `documentSymbol` on `rsync.rs`; `findReferences` on all seven
    methods.
  - **Check:** the rsync tests pass; `make gates`; `speckit validate
    --offline` reports zero `module.pass-through` for the file and no
    retired rule regresses.

- [x] **T002 One `SessionEntity` health method.**
  - **Files:** `src/domain/session.rs`,
    `src/adapters/repo/dashmap/session.rs`.
  - **Requirements:** FR-002, I-1.
  - **Agent:** implement-lead.
  - **Do:** add `health_probe(&mut self, at, healthy)` (noun, so
    `getter-setter` does not fire); delete `set_last_health_check` and
    `set_healthy`; update the adapter call site and the tests.
  - **LSP:** `documentSymbol` on `session.rs`; `findReferences` on both
    setters.
  - **Check:** the session tests pass; `make gates`; the rule is zero for the
    file.

- [x] **T003 One `FlightLeader` publish.**
  - **Files:** `src/ports/connect_flight.rs`,
    `src/application/connect_session.rs`,
    `src/adapters/connect_flight/mod.rs`.
  - **Requirements:** FR-003, I-1.
  - **Agent:** implement-lead.
  - **Do:** add
    `publish(&self, outcome: Result<&SessionEntity, &DomainError>)`;
    delete `succeed` and `fail`; update the four application call sites and
    the three adapter test sites; keep `Drop` on `self.sink.fail(...)`.
  - **LSP:** `documentSymbol` on `connect_flight.rs`; `findReferences` on
    `succeed` and `fail`.
  - **Check:** the flight tests pass; `make gates`; the rule is zero for the
    file.

- [x] **T004 Prove the gate and the retirement.**
  - **Files:** none.
  - **Requirements:** FR-004, FR-005.
  - **Agent:** implement-lead.
  - **Do:** run `make dev && make tools-export-check` (no diff), full
    unfiltered `speckit verify`, and `speckit validate --offline` twice. The
    eight owned sites must be zero on both runs; exactly the three residual
    `complete`/`fail`/`cancel` findings remain for F-03b and the total falls
    26 -> 18. `switch.type-code` and `module.special-general-mix` must stay
    zero. Record both runs and the per-rule delta. Report every moved or
    renamed test so the corpus citations can be requalified before landing.
  - **Runs:** run 1 exit 0, `module.pass-through` 18 (three residual in
    `rsync.rs`: `complete`/`fail`/`cancel`), total 6,262; run 2 identical.
    Eight sites retired; `switch.type-code` and `module.special-general-mix`
    stay 0; no rule in the touched files increased. `make gates` green
    (lib 2,461, integration 2,724); `make tools-export-check` unchanged;
    full `speckit verify` 156/156, 0 unbound. Connect-flight tests run on a
    two-worker multi-thread runtime through `block_on`; cited names unchanged,
    10/10 consecutive runs green. No `#[allow]`/`#[expect]` was added.
  - **Check:** every command exits 0; full verify is 0 failed and 0 unbound;
    no `#[allow]`/`#[expect]` was added (`git diff` grep).

- [x] **T005 Commit.**
  - **Files:** all of T001 to T004.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "refactor(domain): inline pass-through forwards"`, then commit.
  - **Commit:** pending.

## Dependencies

- T001, T002 and T003 are independent; the order is by blast radius.
- T004 follows the three edits.
- T005 follows T004.
- No external system is needed.
