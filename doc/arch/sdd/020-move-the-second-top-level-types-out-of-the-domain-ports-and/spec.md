---
id: 01a2546f-0ed0-771f-a22c-43501174f721
number: 020
slug: move-the-second-top-level-types-out-of-the-domain-ports-and
status: implemented
created_at: 2026-12-08T06:54:54.160999811Z
---
# Feature Specification: Move The Second Top Level Types Out Of Domain, Ports And Application

Feature: 020-move-the-second-top-level-types-out-of-the-domain-ports-and
Created: 2026-12-08

`calisthenics-code.one-type-per-file` reports 109 files with a second
top-level type. Slice 020 is the domain, ports and application half: 13 + 7
+ 30 = 50 files. The detector reports one finding per file, not per extra
type. ADR 0014 governs the move: one type per file, full `crate::` paths, no
`pub use`, narrowest visibility; public lib paths may change.

A move is honest only when the type has a reason to be public to the module
tree. A private helper used only inside the file's main impl stays: moving it
would widen it from private to `pub(crate)`, which is exposure (ADR 0015).

## Why

- A second type hides behind the file's first name.
- ADR 0014 already fixed the convention and the path rule.
- Domain and port types are the public vocabulary; their files are the worst
  place for a second type.
- The rule is recurrent; this half is one sitting.

## Measured groups

| Group | Files |
| --- | ---: |
| `src/domain/` | 13 |
| `src/ports/` | 7 |
| `src/application/` | 30 |

## Behavior after the feature

1. The census records every file, the types sharing it, each type's
   visibility and caller count, and the decision.
2. A public or `pub(crate)` type with a module reason moves to its own file;
   the parent `mod.rs` declares it and production imports use the full path.
3. A private helper used only inside the file's main impl is a residual with
   the exposure reason.
4. A `#[cfg(test)]`-only type is a residual.
5. A wire DTO group whose module path the schema renders stays a residual
   unless `make tools-export-check` stays unchanged.
6. No behavior, wire, error, default or rendered line changes. No
   `#[allow]`/`#[expect]`.
7. `switch.type-code` and `special-general-mix` stay 0; `pass-through` does
   not rise (19). `module.shallow` may rise only by the files whose second
   types were extracted; each is listed as a residual created by F-06, and
   folding it back would undo this rule. Measured: 56 -> 61 (7 new, 2
   retired). A moved test requalifies its citation.
8. Measured: one-type-per-file 109 -> 63 (slice 50 -> 4); 135 new modules;
   4 residuals, all private helpers.

## Invariants

- **I-1** Only censused files are edited.
- **I-2** A moved type keeps its visibility; no widening.
- **I-3** Production imports use the full `crate::` path; tests may use
  `super::`.
- **I-4** Every moved test requalifies its citation; full `speckit verify`
  is 0/0.
- **I-5** No suppression (ADR 0015).
- **I-6** No retired rule rises; a new `module.shallow` or
  `special-general-mix` finding is recorded and assigned.

## User Stories

- As a reader, I want the file name to name its type.
- As a reviewer, I want a private helper to stay private.
- As a reviewer, I want the rule deltas, so that a move does not create a new
  smell.

## Out of Scope

- Adapters, infra, embed and composition; slice 021.
- Wire renames.
- Any behavior fix.

## Functional Requirements

### FR-001 Census the 50 files

Record the types, visibility, caller count and decision per file in
`plan.md`.

**Acceptance.**
The plan has 50 rows and a decision; validate green.

### FR-002 Move the types with a module reason

Move each type to its own file; declare the module; update every import to
the full path; move the tests with their names.

**Acceptance.**
`findReferences` clean per type; tests pass; `make gates`.

### FR-003 Record the residuals

Every private helper, `#[cfg(test)]`-only type and wire DTO group carries its
reason.

**Acceptance.**
The plan lists each residual; the roadmap records the count.

### FR-004 Gate, citations and deltas

`make gates`, `make dev && make tools-export-check` (no diff), full
`speckit verify` (0/0), two `speckit validate --offline` runs; record the
per-rule delta. No retired rule rises.

**Acceptance.**
Full verify 0/0; `crate::infra::mcp::render::connection::tests::disconnect_render_emits_block`
stays green.

## Security Requirements

The program baseline applies (`doc/arch/quality/verification-baseline.md`);
moves keep visibility and layer.

## Acceptance Scenarios

Given the 50 measured files
When  the census runs
Then  each type has a visibility and a decision (FR-001).

Given a type with a module reason
When  it moves
Then  its imports use the full path and its tests keep their names (FR-002).

Given a private helper
When  the slice ends
Then  it stays with the exposure reason (FR-003).

Given the finished tree
When  the gate and full verify run
Then  both are green and no retired rule rose (FR-004).

## Edge Cases

- A type used only by its own file but `pub(crate)` already moves.
- A `#[cfg(test)]` type stays.
- A wire DTO stays if the schema would move.
- A move that creates `module.shallow` is recorded.

## Observability

No metric, span or log line changes.

## Clarifications

Answered on 2026-12-08.

### Q-1 Why split adapters off?

50 files here, 59 there; each is one sitting. The layer boundary is the
natural cut.
