---
status: accepted
date: 2026-12-07
deciders: [Fabricio Archanjo]
consulted: []
informed: []
---

# Module and type moves under D-06

## Context and Problem Statement

Three D-05 rules remove code from where it is: `one-type-per-file` (104
findings), `module.special-general-mix` (4) and `module.shallow` (58). A move
changes a module path, and every importer names the new path. The project
bans `use x::*` in production and requires a full `crate::...` path (D-06);
it also bans `pub use` through `clippy::pub_use`, so a compatibility
re-export is not available.

Four files currently mix a general and a special purpose: the leak watcher,
the rmcp peer, the SSH internal client and the subscription admin. Fifty-eight
modules are long with little surface. A hundred and four files hold a second
top-level type. The port files also hold their request and policy types
(`src/ports/subscriber_lane.rs:50`, `src/ports/rsync_sftp_fs.rs`), and moving
one changes a path other layers import.

The decision is the move convention, not the destination of each type: where
a type belongs is the feature's plan, and the layer table
(`.claude/rules/architecture.md:29-38`) is the boundary.

## Decision Drivers

- D-06: production imports are full `crate::...` paths; no `super::`.
- `clippy::pub_use` is denied, so no re-export shim can hide a path change.
- P-01 and D-03: a move keeps the layer direction and the domain free of I/O.
- P-09: file and module names are en-US, snake_case, and name the type.
- D-12: a move feature is one rule and one layer slice; the compiler names
  every missed importer.
- Hot-path types keep their layout and their lock-free invariants (P-02).
- A test module may use `super::` and glob imports; the production rule does
  not apply inside `#[cfg(test)]`.

## Considered Options

- **Option A — one type per file, imported by its full `crate::` path.**
  Each moved type gets a file named after it; the parent `mod.rs` declares the
  module; every importer switches to the full path. No re-export.
- **Option B — one `types.rs` per module.** The module keeps a single extra
  file with all its types. Fewer files, but a `types.rs` is again a bag of
  types and the `one-type-per-file` finding returns for that file.
- **Option C — `pub use` re-export from the old module.** Importers keep the
  old path. `clippy::pub_use` is denied today, so the lint table would have
  to change; the old module also stays alive as a facade.
- **Option D — `#[path]` or `include!` to keep the path.** The file moves
  but the module path stays. It works, yet a reader cannot find the file from
  the module name and the tree drifts from the paths.

## Decision Outcome

Chosen option: **Option A**.

- A moved type gets a file named after the type in the module that owns it.
  The parent `mod.rs` gains one `pub mod` or `pub(crate) mod` declaration.
- Every production import becomes the full `crate::...` path. Test modules
  may keep `super::` and globs.
- Visibility is the narrowest that compiles: `pub(crate)` unless the type is
  re-exported through a public binary surface. No `pub use` is introduced.
- A `special-general-mix` split names the two purposes in the module doc and
  moves one purpose to its own module; the general purpose keeps the old
  module when it is the smaller side.
- A `shallow` fix either folds the module into its caller or widens its
  surface with the accessor the caller needs; a fold follows the same path
  rule.
- A domain type stays in `domain`, a port type in `ports`; a move never
  changes the layer. A type that would have to cross a layer to find a home
  is a separate decision.
- Module documentation moves with the type. A `//!` block is split, not
  copied.
- The move lands with the import updates in one commit; the compiler is the
  completeness proof.

### Consequences

- Good: the file tree names its types, and the rule reaches zero.
- Good: no facade and no second path; the tree has one name per type.
- Good: the compiler finds every missed importer, so the change is safe.
- Bad: wide path churn in the import lines; a review sees many one-line
  edits around a few moves.
- Bad: the parent `mod.rs` grows one declaration per type; a module with many
  types becomes a list.
- Bad: a public path that a downstream Rust crate used (the crate is a binary,
  but tests and examples import by path) breaks; there is no re-export to
  soften it.
- Bad: a `shallow` fold can grow the caller past the 50-line impl limit, so a
  fold and an `small-entities` split sometimes land together.

### Confirmation

`make check` compiles every target with fixtures; `make gates` is green;
`speckit validate --offline` reports zero `one-type-per-file`,
`module.special-general-mix` and `module.shallow` findings in the slice; no
`super::` appears in a production import; no `pub use` is added; the snapshot
suites are unchanged.

## Pros and Cons of the Options

- **A** — pros: one name per type, compiler-checked, no facade. Cons: path
  churn, `mod.rs` growth.
- **B** — pros: fewer files. Cons: `types.rs` is a new bag and the rule
  returns there.
- **C** — pros: importers untouched. Cons: needs a lint-table change through
  an ADR, and the old path lives forever.
- **D** — pros: no importer churn. Cons: module name and file name diverge;
  `include!` adds a second inclusion mechanism.

## More Information

Related: D-03, D-06, D-12, P-01, P-02, P-09. Program entries F-02, F-04a to
F-04d and F-06a to F-06e in
`doc/arch/quality/code-quality-roadmap.md`. The layer table is
`.claude/rules/architecture.md:29-38`; the mixed modules are
`src/adapters/lifecycle/leak_watcher.rs`,
`src/adapters/notifier/rmcp_peer.rs`,
`src/adapters/ssh/internal/client.rs` and
`src/application/subscription_admin.rs`.

## Open Decisions

- Does the owner accept the loss of a stable Rust path (no re-export), or
  should `clippy::pub_use` be revisited in its own ADR?
- Is `pub(crate)` the default visibility for a moved type, with `pub` only
  for the binary surface?
- When a `shallow` fold and a `small-entities` split collide, which one yields
  in the same feature?

## Acceptance

Accepted by the owner on 2026-12-07.

Reviewed: 2026-12-08

Review note: re-read against master; the full-path and no-pub-use rule governed F-02 and 015, nothing supersedes it.
