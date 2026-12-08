---
id: 01a25509-39aa-71da-97b5-bbf9890b0d13
number: 021
slug: move-the-remaining-second-top-level-types-out-of-adapters
status: implemented
created_at: 2026-12-08T09:43:17.674433413Z
---
# Feature Specification: Move The Remaining Second Top Level Types Out Of Adapters, Infra, Embed And Composition

Feature: 021-move-the-remaining-second-top-level-types-out-of-adapters
Created: 2026-12-08

Slice 2 of F-06: the 59 remaining files outside domain, ports and application
— adapters 39, infra 12, embed 6, composition 2. The 4 application private
helpers stay. ADR 0014 governs the move, ADR 0015 the program; no new ADR.

The 020 review proved three things that become acceptance here: import
re-sorting can strand a `#[cfg(feature = "port_forward")]` attribute; a move
can drop a test assertion or a doc line; an intra-doc link can rot. All three
are checked. The `module.shallow` trade is reported, never silent.

## Why

- A second type hides behind the file's first name.
- The remaining layers hold the same smell; the rule is one feature per
  slice.
- 020 showed the proof must include the no-default-features build, a line
  diff against master and the doc warnings.
- The shallow trade is the accepted cost of extraction.

## Measured groups

| Area | Files |
| --- | ---: |
| `src/adapters/` | 39 |
| `src/infra/` | 12 |
| `src/embed/` | 6 |
| `src/composition/` | 2 |

## Behavior after the feature

1. The census is committed in `plan.md` before any edit: file, types,
   visibility, caller count, decision. No `target/`-only table.
2. A public or `pub(crate)` type with a module reason moves; a private helper
   used only inside the file's main impl stays (exposure), as does a
   `#[cfg(test)]`-only type and any move that changes
   `make tools-export-check`.
3. `cargo check --no-default-features` (lib and all-targets) is clean: a
   `#[cfg(feature = "port_forward")]` attribute is never stranded by an
   import re-sort.
4. Every moved test body and doc comment is compared against master; no line
   is dropped.
5. `cargo doc --no-deps` warnings do not exceed the pre-slice baseline;
   intra-doc links are requalified.
6. `switch.type-code` and `special-general-mix` stay 0; `pass-through` does
   not rise. `module.shallow` may rise only by the files whose types were
   extracted, each listed as a residual; the per-rule before/after is
   reported.
7. A CHANGELOG `[Unreleased]` line is part of the commit (docs-lead).
8. Measured: 90 types into 90 modules (adapters 31, infra 48, embed 11,
   composition 0); residual files 33/11/4/2 plus the 4 application residuals.
   Seven doc-link residuals stay in `results.rs`. One-type-per-file 63 -> 54; shallow 60 -> 68 (8 new, 1 retired);
   pass-through 13 -> 13; switch.type-code and special-general-mix 0.
9. No behavior, wire, error, default or rendered line changes. No
   `#[allow]`/`#[expect]`.

## Invariants

- **I-1** Only censused files are edited; the census is committed first.
- **I-2** A moved type keeps its visibility; no widening.
- **I-3** Production imports use the full `crate::` path; tests may use
  `super::`.
- **I-4** Every moved test requalifies its citation; full `speckit verify`
  is 0/0.
- **I-5** No suppression (ADR 0015).
- **I-6** Rule totals: no retired rule rises; the shallow trade is reported.

## User Stories

- As a reader, I want the file name to name its type.
- As a reviewer, I want the no-default-features and doc proofs, so that a
  move cannot silently break a feature gate or a link.
- As a reviewer, I want the shallow trade listed, so that the extraction cost
  is visible.

## Out of Scope

- The 4 application residuals.
- Wire renames.
- Any behavior fix.

## Functional Requirements

### FR-001 Commit the census

Record the file, types, visibility, caller count and decision for all 59 in
`plan.md`.

**Acceptance.**
The plan has 59 rows and a decision; validate green.

### FR-002 Move the types with a module reason

Move each type to its own file; declare it; update imports to the full path;
move tests with their names and bodies.

**Acceptance.**
`findReferences` clean; `cargo check --no-default-features` lib and
all-targets clean; `make gates`.

### FR-003 Record the residuals and the trade

Every private helper, test-only type and wire DTO carries its reason; every
new `module.shallow` finding is listed as a residual with the extracting file.

**Acceptance.**
The plan lists each residual; the per-rule before/after is recorded.

### FR-004 Full proof and citations

`make gates`, `make dev && make tools-export-check` (no diff),
`cargo check --no-default-features` both targets, `cargo doc --no-deps`
against the baseline, full `speckit verify` (0/0), two `speckit validate
--offline` runs; every moved test citation requalified.

**Acceptance.**
Full verify 0/0; no retired rule rose; CHANGELOG line present.

## Security Requirements

The program baseline applies (`doc/arch/quality/verification-baseline.md`);
moves keep visibility and layer, and the feature-gated build is proved.

## Acceptance Scenarios

Given the 59 measured files
When  the census is committed
Then  every file has a visibility and a decision (FR-001).

Given a type with a module reason
When  it moves
Then  the no-default-features check is clean and its tests keep their names
      and bodies (FR-002).

Given a private helper or a new shallow finding
When  the slice ends
Then  it is recorded with its reason (FR-003).

Given the finished tree
When  the full proof runs
Then  verify is 0/0 and no retired rule rose (FR-004).

## Edge Cases

- A `port_forward`-gated item keeps its attribute after import sorting.
- A moved test body is diffed against master.
- An intra-doc link is updated or the warning is below baseline.
- A wire DTO stays if `tools-export-check` would move.

## Observability

No metric, span or log line changes.

## Clarifications

Answered on 2026-12-08.

### Q-1 Why one feature and not adapters plus the rest?

59 files is one sitting; the groups are recorded so the review can follow the
areas.
