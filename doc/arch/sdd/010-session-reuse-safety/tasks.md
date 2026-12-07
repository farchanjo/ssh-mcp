# Tasks: Session Reuse Safety

## Task Breakdown

Three commits, one per defect, in the order FR-A, FR-B, FR-C. Each commit
carries its tests. The file map of `plan.md` is the only file set; the
acceptance names of `spec.md` are the only tests. Decisions D-1 to D-8 are
settled and are not reopened here.

Build rules for every task that builds: `CARGO_BUILD_JOBS=4`; dev profile; no
`-j`, no `--release`, no `nice`/`taskset`; nextest is the only test runner and
runs with `cargo nextest run --test-threads num-cpus`.

Navigation rules for every task that changes Rust: use the LSP tool, never
`grep`, for symbols — `documentSymbol` before reading a file whole,
`workspaceSymbol` with a query for a symbol known by name, `findReferences`
before a signature change, `prepareCallHierarchy`/`incomingCalls` before
changing a caller. Text search is allowed only for a log line, an error
string, a configuration key or a Gherkin/Markdown/TOML file.

Every task that changes code proves with `make gates` on its own commit before
the next commit starts.

## Batch 1 — FR-A single-flight auto connects (commit 1)

- [x] **T001 Record ADR 0010 and open the implement scope.**
  - **Files:** `doc/arch/adr/0010-session-reuse-safety.md`,
    `doc/arch/speckit.toml`.
  - **Requirements:** FR-011.
  - **Agent:** spec-lead.
  - **Do:** MADR 4.0 record with the context, the drivers, all three options,
    the chosen option and both consequence directions. The number is the one
    `speckit specify` minted; numbers 0010 to 0012 also name product ADRs
    under `docs/adr/`, so the record uses its own path when it means itself.
    The owner accepted the record on 2026-12-07. Add the `[guard]` table with
    `specScopeGlobs` for the implementation directories the tasks name; the
    derived feature, `doc/arch/**` and `doc/.specify/**` globs stay implicit.
  - **Check:** `speckit validate` has no `madr` finding and
    `speckit guard check` allows every path a task names.

- [x] **T002 Add the `ConnectIdentity` value object.**
  - **Files:** `src/domain/identity.rs`.
  - **Requirements:** FR-001.
  - **Agent:** implement-lead.
  - **Do:** add `ConnectIdentity { address: Address, username: String }` with
    `new`, `address()`, `username()`, `Hash`, `Eq` and a unit test that the
    same pair is equal and a different port is not. Keep the module free of
    I/O.
  - **LSP:** `documentSymbol` on `src/domain/identity.rs`; `workspaceSymbol`
    with query `matches_identity` to confirm the compare pair.
  - **Check:** the new unit test passes; `make gates`.

- [x] **T003 Add the `ConnectFlightPort`.**
  - **Files:** `src/ports/connect_flight.rs` (new), `src/ports/mod.rs`.
  - **Requirements:** FR-005.
  - **Agent:** implement-lead.
  - **Do:** declare `FlightBegin { Leader(FlightLeader), Follower(Result<
    SessionEntity, DomainError>) }` and the async port
    `LocalConnectFlightPort` with `begin`, under
    `#[trait_variant::make(ConnectFlightPort: Send)]` so the public alias is
    the `Send`-bounded AFIT surface the other async ports use. `FlightLeader`
    exposes `succeed` and `fail` and documents the drop release. No `tokio`,
    `dashmap` or `russh` type in the signature.
  - **LSP:** `documentSymbol` on `src/ports/mod.rs`; `workspaceSymbol` with
    query `SessionEntity`; `documentSymbol` on `src/ports/ssh_client.rs` to
    copy the `trait_variant` shape.
  - **Check:** `make check`; the module holds no `Mutex`/`RwLock`.

- [x] **T004 Add the `DashMap` + `Notify` flight adapter.**
  - **Files:** `src/adapters/connect_flight/mod.rs` (new),
    `src/adapters/mod.rs`.
  - **Requirements:** FR-001, FR-002, FR-003, NFR-003, NFR-004.
  - **Agent:** implement-lead.
  - **Do:** implement the port over
    `DashMap<ConnectIdentity, Arc<FlightSlot>>`; the slot holds
    `Notify` + `OnceCell<Result<SessionEntity, DomainError>>`. `begin` uses
    `entry`: occupied waits on `notified()` created before re-checking the
    cell, then reads it; vacant inserts and returns `Leader`. `succeed` /
    `fail` set the cell (`OnceCell::set`), `notify_waiters()` and remove the
    key. `FlightLeader::drop` publishes
    `DomainError::ConnectFailed("connect cancelled")` when neither ran. Add
    unit tests: one leader and one follower, leader error to two followers,
    dropped leader releases the slot, a completed flight leaves the map empty.
  - **LSP:** `documentSymbol` on the new module; `goToDefinition` on
    `Notify` only through `hover`.
  - **Check:** the adapter tests pass; `make gates`.

- [x] **T005 Wire the flight into `ConnectSessionUseCase` as a generic.**
  - **Files:** `src/application/connect_session.rs`, `src/composition/mod.rs`,
    `src/infra/mcp/tool_router.rs`.
  - **Requirements:** FR-001, FR-002, FR-003, FR-004, FR-005.
  - **Agent:** implement-lead.
  - **Do:** add the parameter `F: ConnectFlightPort + Send + Sync` to
    `ConnectSessionUseCase`, the field `flight: Arc<F>` and the sixth `new`
    argument; add the same parameter to `UseCases` (declaration and `connect`
    field) and to the five `UseCases` instantiations and three helper
    signatures listed below. After the explicit-id attempt, route `Auto`
    through `execute_auto_flight` (leader: probe, decide, connect, publish;
    follower: `Reused` with its own `persistent`, or the error). Leave
    `ForceNew` and `Suggest` on the current path. Build the real
    `ConnectFlightAdapter` in the test module's `build_use_case`. Add the
    tests of FR-001 to FR-004 and FR-009, including the follower probe-count
    assertion.
  - **Construction sites:** `src/application/connect_session.rs:479` (test)
    and `src/composition/prod.rs:370`.
  - **Type sites:** `src/composition/mod.rs:96`, `:118`;
    `src/composition/prod.rs:174`; `src/infra/mcp/tool_router.rs:1519`,
    `:1549`, `:2765`, `:2839`, `:4162`, `:3256`, `:3462`, `:3483`.
  - **LSP:** `documentSymbol` on `connect_session.rs`; `findReferences` on
    `ConnectSessionUseCase::new` and on the type (the list above is the
    result); `prepareCallHierarchy` on `execute`.
  - **Check:** the new tests and the existing `connect_session` tests pass;
    `make gates`.

- [x] **T006 Pin the adapter in the composition root.**
  - **Files:** `src/composition/prod.rs`.
  - **Requirements:** FR-005.
  - **Agent:** implement-lead.
  - **Do:** add `ConcreteConnectFlight = ConnectFlightAdapter` beside the other
    concrete aliases, add it to the `ProdUseCases` alias (`:174`), build one
    instance and pass it as the sixth `new` argument (`:370-376`). The
    production container is the only place the adapter is chosen.
  - **LSP:** `workspaceSymbol` with query `ConnectSessionUseCase::new`;
    `incomingCalls`; `documentSymbol` on `prod.rs`.
  - **Check:** `make check`; the wiring test of the composition, if any,
    stays green.

- [x] **T007 Add the loom model.**
  - **Files:** `tests/lockfree_invariants.rs`.
  - **Requirements:** FR-005, NFR-004.
  - **Agent:** implement-lead.
  - **Do:** `#[cfg(loom)]` model of the slot with one leader and two
    followers; assert exactly one leader and that every registered follower
    observes an outcome. Follow the file's existing `loom::model` shape. The
    model is written but not run locally; CI owns the loom job.
  - **Check:** `make gates` skips `#[cfg(loom)]`; the CI loom job runs
    `RUSTFLAGS="--cfg loom" cargo test --test lockfree_invariants --release`.

- [x] **T008 Commit FR-A.**
  - **Files:** all of T001 to T007.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "feat(connect): single-flight auto session reuse"`, then commit.
  - **Commit:** `7de0fd2`.

## Batch 2 — FR-B `ssh_run` keeps what it reused (commit 2)

- [x] **T009 Return the connect origin.**
  - **Files:** `src/infra/mcp/tool_router.rs`.
  - **Requirements:** FR-006.
  - **Agent:** implement-lead.
  - **Do:** add `ConnectOrigin { Created, Reused }`; make
    `session_id_from_connect` return `(SessionId, ConnectOrigin)`; keep the
    `Suggested` `Internal` arm.
  - **LSP:** `documentSymbol` on `tool_router.rs`; `findReferences` on
    `session_id_from_connect` and `connect_for_run`.
  - **Check:** `make check`.

- [x] **T010 Gate the disconnect on the origin.**
  - **Files:** `src/infra/mcp/tool_router.rs`.
  - **Requirements:** FR-006, FR-007.
  - **Agent:** implement-lead.
  - **Do:** thread `created` through `connect_for_run` and
    `run_disconnect_after`; return `false` when `!disconnect_after ||
    !created`. Keep the created-session behavior, including tolerating a
    disconnect failure.
  - **LSP:** `prepareCallHierarchy` on `run_one_shot`; `outgoingCalls`.
  - **Check:** `make gates`.

- [x] **T011 Add the origin tests.**
  - **Files:** `src/infra/mcp/tool_router.rs`.
  - **Requirements:** FR-006.
  - **Agent:** implement-lead.
  - **Do:** seed a healthy session and assert `ssh_run` keeps it with no
    `Disconnect` call; assert a fresh identity is connected then disconnected.
  - **Check:** the new tests pass; `make gates`.

- [x] **T012 Add the render value tests.**
  - **Files:** `src/infra/mcp/render/execute.rs`.
  - **Requirements:** FR-007.
  - **Agent:** implement-lead.
  - **Do:** assert the Markdown line and the structured key both say `false`
    on a reuse and `true` on a create. The existing render tests stay
    unchanged.
  - **Check:** the new tests pass; `make gates`.

- [x] **T013 Update the `ssh_run` description.**
  - **Files:** `src/infra/mcp/tool_router.rs` (description at `:2295`).
  - **Requirements:** FR-012.
  - **Agent:** implement-lead.
  - **Do:** state in `Workflow` step 3 and in `Cost:` that the disconnect
    happens only when the call created the session; a reused session stays
    open. No new section, no line removed.
  - **Check:** `make dev && make tools-export-check` exits 0.

- [x] **T014 Add `test_ssh_run_reused_session_stays_connected` to
  `scripts/test_v47_ssh_run.py`.**
  - **Files:** `scripts/test_v47_ssh_run.py`.
  - **Requirements:** FR-006, FR-007.
  - **Agent:** ops-lead.
  - **Do:** one case that runs `disconnect_after=false`, then a default call
    against the same process and identity, and asserts `disconnected` is
    `false` and the session is still listed; disconnect in cleanup. Do not
    change `test_ssh_run_happy_path_disconnects_by_default`: every test gets a
    fresh server process (`scripts/helpers/fixtures.py:176-186`).
  - **Check:** the file passes under the project `.venv`.

- [x] **T015 Write the `DISCONNECTED` rule into `docs/API.md`,
  `docs/MIGRATION.md` and `CHANGELOG.md`.**
  - **Files:** `docs/API.md` (`:419-440`), `docs/MIGRATION.md`,
    `CHANGELOG.md`, `llms.txt`.
  - **Requirements:** FR-012.
  - **Agent:** docs-lead.
  - **Do:** state that `DISCONNECTED` is `true` only when the call created and
    disconnected the session, and that a reused session stays open under
    `disconnect_after=true`. One `Fixed` entry per defect. `llms.txt`
    already gained the feature 010 spec link when the corpus was reindexed;
    keep it.
  - **Check:** the quoted lines still match the render; no other API row
    changes.

- [x] **T016 Commit FR-B with `fix(mcp): keep ssh_run sessions it reused`.**
  - **Files:** all of T009 to T015.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, then `speckit commit check --message
    "fix(mcp): keep ssh_run sessions it reused"`, then commit.
  - **Commit:** `9ffcef7`.

## Batch 3 — FR-C bounded health probe (commit 3)

- [x] **T017 Bound the whole probe with one deadline.**
  - **Files:** `src/adapters/ssh/internal/client.rs`.
  - **Requirements:** FR-008, NFR-002.
  - **Agent:** implement-lead.
  - **Do:** compute one `time::Instant::now() + timeout`; run
    `open_and_exec_command` under `time::timeout_at` (pre-channel timeout
    returns `timed_out: true`, `exit_code: -1`, empty buffers) and
    `collect_sync_output` under the same deadline (timeout keeps partial
    buffers, logs the existing warning, then closes the channel). Remove the
    now-redundant single `time::timeout`.
  - **LSP:** `documentSymbol` on `client.rs`; `findReferences` on
    `execute_ssh_command` (two callers: sync execute and `health_check`).
  - **Check:** `make gates`.

- [x] **T018 Add the deadline test.**
  - **Files:** `src/adapters/ssh/internal/client.rs`.
  - **Requirements:** FR-008.
  - **Agent:** implement-lead.
  - **Do:** hold the open phase on a pending future under paused tokio time
    (`tokio::time::pause`/`advance`, dev-only `test-util`) and assert the
    bounded call returns `timed_out` without wall-clock waiting. The second
    test, `bounded_open_returns_the_channel_inside_the_deadline`, covers the
    in-deadline path.
  - **Check:** both tests pass; `make gates`.

- [x] **T019 Add the adapter timeout-mapping test.**
  - **Files:** `src/adapters/ssh/russh_adapter.rs`.
  - **Requirements:** FR-008, FR-009.
  - **Agent:** implement-lead.
  - **Do:** assert `health_check` maps `timed_out` to `DomainError::Timeout`.
  - **Check:** the test passes; `make gates`.

- [x] **T020 Prove the purge paths.**
  - **Files:** `src/application/connect_session.rs`,
    `src/application/list_sessions.rs`.
  - **Requirements:** FR-009, FR-010.
  - **Agent:** implement-lead.
  - **Do:** queue a `Timeout` probe in each use-case test module and assert
    the session is removed and counted (`replaced` / `removed_dead`); keep the
    serial ordering tests unchanged.
  - **LSP:** `documentSymbol` on both test modules.
  - **Check:** the new tests and the ordering tests pass; `make gates`.

- [x] **T021 Add the FR-011 and FR-012 proofs.**
  - **Files:** `tests/session_reuse_safety.rs` (new).
  - **Requirements:** FR-011, FR-012.
  - **Agent:** implement-lead.
  - **Do:** one test reads
    `doc/arch/adr/0010-session-reuse-safety.md` and asserts it carries
    `status:`, `deciders:` with a non-empty list, the three option headings
    and both consequence lines; one test renders a reused and a created
    `ssh_run` response and asserts the `DISCONNECTED:` line, the
    `"disconnected"` key and their boolean types are present in both.
  - **Check:** the new test binary passes; `make tools-export-check` exits 0.

- [x] **T022 Commit FR-C with `fix(ssh): bound the health probe end to end`.**
  - **Files:** all of T017 to T021.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, then `speckit commit check --message
    "fix(ssh): bound the health probe end to end"`, then commit.
  - **Commit:** the Batch 3 commit that carries this tick.

## Dependencies

- T001 precedes every code task (P-08).
- T002 precedes T003 and T004; T004 precedes T005; T005 precedes T006 and
  T007.
- T009 precedes T010 and T011; T012 and T013 follow T010; T014 follows T010.
- T017 precedes T018 and T019.
- T021 depends on T012 and T017.
- The three commits are independent; the order above is the rebase-safe order.
- No external system is needed. The Python case of T014 needs the local sshd
  fixture (`scripts/helpers/local_sshd.py`), which the suite already owns.
