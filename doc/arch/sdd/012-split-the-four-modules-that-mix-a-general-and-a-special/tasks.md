# Tasks: Split The Four Modules That Mix A General And A Special

## Task Breakdown

Four moves, four commits, one rule. Every task that changes Rust uses the LSP
tool for symbols: `documentSymbol` before reading a file whole,
`workspaceSymbol` with a query for a symbol known by name, `findReferences`
before moving a type or function. Text search is allowed for a log line, an
error string or a Markdown/TOML/CUE file.

Rules for every task: no new `#[allow]`/`#[expect]` (ADR 0015); no behavior
or wire change; production imports are full `crate::` paths (D-06); tests may
use `super::`; a moved test keeps its name. Build rules: `CARGO_BUILD_JOBS=4`;
dev profile; no `-j`, no `--release`, no `nice`/`taskset`; nextest is the
only runner. Every task that changes code proves with `make gates` before the
next task starts.

- [x] **T001 Split the leak watcher from the alert vocabulary.**
  - **Files:** `src/adapters/lifecycle/leak_risk.rs` (new),
    `src/adapters/lifecycle/leak_watcher.rs`,
    `src/adapters/lifecycle/mod.rs`, `src/composition/prod.rs`,
    `src/infra/mcp/resource_handlers.rs`,
    `src/infra/mcp/render/connection.rs`.
  - **Requirements:** FR-001, I-1, I-3.
  - **Agent:** implement-lead.
  - **Do:** move `LeakRiskAlert`, `LeakRiskSeverity`, `LeakWatcherProbe` and
    `alert_canonical_uri` to `leak_risk.rs` with their doc comments and the
    alert tests; keep the watcher, config, handle, constants, scan loop and
    `classify` in `leak_watcher.rs`; declare the module; update the three
    import sites to the full path. No rename.
  - **LSP:** `documentSymbol` on both files; `findReferences` on
    `LeakRiskAlert`, `LeakRiskSeverity`, `LeakWatcherProbe` and
    `alert_canonical_uri`.
  - **Check:** the moved tests and the watcher tests pass; `make gates`;
    `speckit validate --offline` reports zero `module.special-general-mix` for
    both files and no other rule in the slice rises.

- [x] **T002 Split the rmcp handle from the peer table.**
  - **Files:** `src/adapters/notifier/rmcp_peer_handle.rs` (new),
    `src/adapters/notifier/rmcp_peer.rs`,
    `src/adapters/notifier/mod.rs`, `src/adapters/notifier/rmcp_adapter.rs`.
  - **Requirements:** FR-002, I-1, I-2.
  - **Agent:** implement-lead.
  - **Do:** move `PeerKey`, `peer_key_from_context` and `RmcpPeerHandle` to
    the new module; keep `PeerTable` and `new_peer_table`; add the two type
    aliases so `infra::mcp::peer_handle` keeps compiling; update doc links
    and imports. No `pub use`.
  - **LSP:** `documentSymbol` on both files; `findReferences` on `PeerKey`,
    `RmcpPeerHandle` and `new_peer_table`.
  - **Check:** the peer-table tests and the dyn-safety assertion pass;
    `make gates`; the rule is zero for both files and no other rule rises.

- [x] **T003 Split command execution from connection setup.**
  - **Files:** `src/adapters/ssh/internal/command.rs` (new),
    `src/adapters/ssh/internal/command_async.rs` (new),
    `src/adapters/ssh/internal/client.rs`,
    `src/adapters/ssh/internal/mod.rs`, `src/adapters/ssh/russh_adapter.rs`,
    `src/adapters/sftp/internal/sftp.rs`.
  - **Requirements:** FR-003, I-1, I-3, I-5.
  - **Agent:** implement-lead.
  - **Do:** move the synchronous exec/channel/collection functions and their
    tests to `command.rs`; move the async exec, collect loop, PTY shell and
    timeout helpers and the `terminal` tests to `command_async.rs`; keep
    address, config, connect, auth and connection retry in `client.rs`;
    declare both modules and update the two import sites. No rename.
  - **LSP:** `documentSymbol` on `client.rs`; `findReferences` on every moved
    function and on `CollectStop`/`CollectBuffers`.
  - **Check:** the moved tests pass under their new module path; `make gates`;
    the rule is zero for all three files and no other rule rises.

- [x] **T004 Split the subscription use cases by purpose.**
  - **Files:** `src/application/subscription_admin.rs` and its six submodules
    `subscribe.rs`, `unsubscribe.rs`, `toggle.rs`, `filter.rs`, `replay.rs`,
    `query.rs`; `src/composition/mod.rs`, `src/composition/prod.rs`,
    `src/infra/mcp/tool_router.rs`, `src/infra/mcp/render/subscription.rs`.
  - **Requirements:** FR-004, I-1, I-6.
  - **Agent:** implement-lead.
  - **Do:** turn `subscription_admin.rs` into a module root; move each DTO,
    use case and its tests to the purpose file; update the import sites to the
    full submodule path; keep every test name and assertion. `query` takes
    list, stats, daemon stats and `summary_kind_str`.
  - **LSP:** `documentSymbol` on `subscription_admin.rs`; `findReferences` on
    every moved use case and DTO.
  - **Check:** the moved tests pass; `make gates`; the rule is zero for the
    root and the six files and no other rule rises.

- [x] **T005 Prove the gate and the retirement.**
  - **Files:** none.
  - **Requirements:** FR-005, FR-006.
  - **Agent:** implement-lead.
  - **Do:** run `make dev && make tools-export-check` (no diff), the four
    snapshot suites, `speckit verify --filter split-the-four-modules-that-mix-a-general-and-a-special`,
    and `speckit validate --offline` twice. The rule must be zero on both
    runs; no other rule may rise except the accounted scan-horizon moves.
  - **Runs:** run 1 exit 0, `module.special-general-mix` 0, total 6,272;
    run 2 exit 0, rule 0, total 6,272. Deltas vs the pre-feature census:
    `module.special-general-mix` 4 -> 0, `module.shallow` 58 -> 60
    (`command.rs`, `command_async.rs`, F-04), `one-type-per-file` 104 -> 110
    (F-06); other counts rose only because shorter files fell inside the
    validator scan horizon. `make gates` green; `make tools-export-check`
    exit 0; `speckit verify` 6/6.
  - **Check:** every command exits 0; the two validate runs agree on the rule
    lines; no `#[allow]`/`#[expect]` was added (`git diff` grep).

- [x] **T006 Commit.**
  - **Files:** all of T001 to T005, plus the ADR 0001 review note and the
    `Dockerfile` guard glob in `doc/arch/speckit.toml`; both ride in this
    commit and are named in the body.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "refactor(corpus): split four general/special modules"`, then commit.
  - **Commit:** pending.

## Dependencies

- T001, T002, T003 and T004 are independent; the order is smallest blast
  radius first.
- T005 follows the four moves.
- T006 follows T005.
- No external system is needed.
