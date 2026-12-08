---
status: accepted
date: 2026-12-07
deciders: [Fabricio Archanjo]
consulted: []
informed: []
---

# Split the four general/special modules by purpose

## Context and Problem Statement

`speckit validate --offline` reports four `module.special-general-mix`
findings: `src/adapters/lifecycle/leak_watcher.rs` (767 lines),
`src/adapters/notifier/rmcp_peer.rs` (290), `src/adapters/ssh/internal/client.rs`
(1,733) and `src/application/subscription_admin.rs` (2,196). Each module
carries a general mechanism and a specific purpose, and the specific purpose
is the smaller, findable half: the `SUB_LEAK_RISK` alert vocabulary under a
watcher, the rmcp handle under a peer table, command I/O under a connection,
and eight use cases under subscribe.

The rule is recurrent. ADR 0014 settles the move convention (one type per
file where the rule asks, full `crate::` imports, no `pub use`, narrowest
visibility); ADR 0015 is the program gate and forbids a new suppression. This
record settles the purpose boundary of each of the four splits and the
compatibility points the moves must keep.

## Decision Drivers

- D-12: a file name should name what a reader finds there.
- ADR 0014: production imports are full `crate::` paths; no `pub use`; tests
  may use `super::`.
- P-01 and the layer table: a moved type stays in its layer, and `infra` may
  import `adapters::notifier::rmcp_peer` only.
- P-04: the wire is frozen; the moves change no bytes or rendered line.
- P-02: no atomic, `DashMap`, `ArcSwap` or channel shape changes.
- ADR 0015: no `#[allow]`/`#[expect]`; the rule must reach zero.
- The change must stay reviewable: four file-local commits, no behavior fix.

## Considered Options

- **Option A — split each module along its two purposes.** The general
  mechanism keeps the original file; the specific purpose moves to a file
  named for it. Compatibility aliases only where `infra` would otherwise
  import a path outside the layer allow-list.
- **Option B — one type per file everywhere.** The most granular split, but
  it overlaps F-06 and turns one feature into the whole file tree.
- **Option C — keep the modules and add a `[constitution] suppress`.** The
  finding is demoted to `info`; the recurrence item keeps firing.
- **Option D — a facade module per slice.** `pub use` from the old path keeps
  importers stable, but `clippy::pub_use` is denied.

## Decision Outcome

Chosen option: **Option A**.

Accepted under the program delegation of ADR 0015.

- `leak_watcher.rs` keeps the watcher, config, handle, constants, scan loop
  and `classify`; `leak_risk.rs` takes `LeakRiskAlert`, `LeakRiskSeverity`,
  `LeakWatcherProbe` and `alert_canonical_uri`.
- `rmcp_peer.rs` keeps `PeerTable` and `new_peer_table`, because `infra` is
  allowed to import only that module. `rmcp_peer_handle.rs` takes `PeerKey`,
  `peer_key_from_context` and `RmcpPeerHandle`. `rmcp_peer.rs` keeps a type
  alias `pub type RmcpPeerHandle = ...` so `infra::mcp::peer_handle` keeps its
  surface; a type alias is not a `pub use`. The aliases kept for `infra`
  around `PeerTable` and `RmcpPeerHandle` are type aliases, never `pub use`
  re-exports (ADR 0014 forbids them); every caller imports the moved items by
  their full `crate::` path.
- `client.rs` keeps address parsing, client config, connect, auth chain and
  connection retry; `command.rs` takes synchronous exec, channel open, retry
  and collection; `command_async.rs` takes async exec, the collect loop, the
  PTY shell and the timeout helpers.
- `subscription_admin.rs` becomes a module root declaring `subscribe`,
  `unsubscribe`, `toggle`, `filter`, `replay` and `query`. Each file carries
  its DTOs, use case and tests; `query` groups the three read-only use cases.
- A moved test keeps its name; only its module path changes.
- No behavior fix rides along. The clone semantics of `probe_current_alerts`
  and the `else` arms stay for their own features.

### Consequences

- Good: each file name predicts its content, and the four findings clear.
- Good: the layer allow-list is preserved by keeping `PeerTable` in
  `rmcp_peer` and aliasing the handle.
- Good: the compiler names every missed import; no dynamic dispatch is added.
- Bad: the move is wide in import lines, and two aliases exist for one type.
- Bad: `command_async.rs` still exceeds 500 lines (`command.rs` is 348); the
  one-type-per-file feature will split it further.
- Bad: the subscription test module is split with its use case, so a test that
  drives several use cases must pick one file.
- Bad: `infra::mcp::peer_handle` now reaches two adapter modules; a future
  layer-table edit must keep both.

### Confirmation

`make check` compiles every target with fixtures; `make gates` is green;
`make dev && make tools-export-check` exits 0 with no diff; the snapshot
suites are unchanged; `speckit validate --offline` reports zero
`module.special-general-mix` findings on two consecutive runs with no other
rule increased; no `#[allow]`/`#[expect]` is added.

## Pros and Cons of the Options

- **A** — pros: purpose-named files, layer rule kept, reviewable. Cons: import
  churn, two aliases, two files still long.
- **B** — pros: maximal granularity. Cons: duplicates F-06 and grows the
  feature.
- **C** — pros: no code churn. Cons: the finding and the recurrence stay.
- **D** — pros: stable imports. Cons: needs a lint-table change and keeps the
  old module as a permanent facade.

## More Information

Related: ADR 0014, ADR 0015, D-03, D-12, P-01, P-02, P-04. Program entry F-02
in `doc/arch/quality/code-quality-roadmap.md`. The four sites are
`src/adapters/lifecycle/leak_watcher.rs`,
`src/adapters/notifier/rmcp_peer.rs`,
`src/adapters/ssh/internal/client.rs` and
`src/application/subscription_admin.rs`. The layer allow-list is
`.claude/rules/architecture.md:29-38`.

## Open Decisions

- Does the owner accept the `RmcpPeerHandle` type alias, or must `infra`
  import `rmcp_peer_handle` directly and the layer table gain the path?
- Is `query` the right home for list, stats and daemon stats, or should they
  be three files now?
- Does `command_async.rs` keep the PTY shell, or does the shell move to its
  own file?

Reviewed: 2026-12-08

Review note: re-read against master; the four splits landed, the PeerTable alias rule holds, nothing supersedes it.
