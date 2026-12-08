---
id: 01a25401-f3a1-75f1-ad23-c7ee80113a9e
number: 016
slug: census-and-resolve-the-sixty-module-shallow-findings-fold-a
status: implemented
created_at: 2026-12-08T04:55:43.777177444Z
---
# Feature Specification: Census And Resolve The Sixty Module Shallow Findings

Feature: 016-census-and-resolve-the-sixty-module-shallow-findings-fold-a
Created: 2026-12-08

`module.shallow` reports sixty modules as long with almost no public surface.
The fix is "fold the module into its caller or widen the useful surface". A
module that is an implementation detail of one caller is folded; a module with
real external callers may widen; the rest is a residual with a reason. Making
a private helper `pub` only to satisfy the detector is exposure, not a fix.

This is F-04 of the lean program. One feature for the rule, no `## Crew`, no
ADR: moves are governed by ADR 0014 and the program by ADR 0015.

## Why

- A shallow module hides its work; the caller cannot tell what it must know.
- Folding removes a hop; widening gives a real caller the surface it needs.
- The port traits, the wire codecs and the repository impls are shallow by
  design: their public surface is the contract, not the implementation.
- The rule is recurrent; the honest outcome may be mostly residuals.

## Measured groups

| Group | Files | Decision |
| --- | ---: | --- |
| `src/ports/` | 8 | residual: the trait is the surface |
| `src/adapters/rsync/wire/` | 10 | residual: codec functions, one caller chain |
| `src/adapters/repo/dashmap/` | 6 | residual: one impl per entity |
| `src/application/` | 4 | residual: `execute` is the surface |
| `src/infra/mcp/` | 5 | residual: router and handlers |
| `src/embed/` | 5 | residual: binary concern |
| `src/composition/` | 3 | residual: root |
| other `src/adapters/` | 21 | 6 folds, 15 residuals with reasons |

The census decided each of the twenty-one: 6 fold (one caller each), 15 stay
with a reason (caller count, port impl, or fold side effect). No widening was
needed. The two folds retire `sftp/executor.rs` and `subscription/filter.rs` and
create one new site at `notifier/rmcp_peer.rs:186`; the net is 110 -> 109 for
F-06.

## Behavior after the feature

1. The census records, per module, the line count, the public item count, the
   caller count and the decision.
2. A folded module disappears into its caller; its tests move and keep their
   names.
3. A widened module exposes only the item a real caller uses; private helpers
   stay private.
4. Every residual carries its reason in the plan and the roadmap.
5. No behavior, wire, error, default or rendered line changes. No
   `#[allow]`/`#[expect]` is added.
6. The measured count is 60 -> 55; no rule total rises. New
   `one-type-per-file` findings are recorded against F-06.

## Invariants

- **I-1** Only censused modules are edited.
- **I-2** Folding creates no new `one-type-per-file` finding without a
  recorded reason.
- **I-3** Visibility-only widening is not used.
- **I-4** The wire is byte-identical (P-04).
- **I-5** No suppression (ADR 0015).
- **I-6** Every moved or renamed test is reported for citation requalification.

## User Stories

- As a maintainer, I want a one-caller module folded, so that the caller reads
  whole.
- As a caller, I want only the item I use exposed, so that the surface is the
  contract.
- As a reviewer, I want a residual reason, so that a later pass does not
  re-open it.

## Out of Scope

- The rules in Phase C; they follow.
- Any behavior fix.
- Integration and docs files.

## Functional Requirements

### FR-001 Census all sixty modules

Record line count, public item count and caller count per module, and the
decision (fold / widen / residual) with its reason in `plan.md`.

**Acceptance.**
The plan carries all sixty rows and the decision; `speckit validate
--offline` green.

### FR-002 Fold the private single-caller modules

A module with one caller and no public surface folds into that caller; the
tests move with their names. If the fold would create a
`one-type-per-file` finding, the plan records it and F-06 owns it.

**Acceptance.**
Each fold names its caller; the affected tests pass unchanged.

### FR-003 Widen only for real callers

A module with more than one external caller exposes the one item they use;
anything else stays private.

**Acceptance.**
Each widening names its callers and the item; `make check` compiles with
fixtures.

### FR-004 Record the residuals

Every module that stays carries its reason: contract surface, one-impl-per-
entity, binary concern or root.

**Acceptance.**
The plan and roadmap list each residual with its reason.

### FR-005 Gate and no regression

`make gates`, `make dev && make tools-export-check` (no diff), full
`speckit verify` (0 failed, 0 unbound). Retired rules stay zero.

**Acceptance.**
`crate::infra::mcp::render::connection::tests::disconnect_render_emits_block`
stays green; full verify is 0/0.

## Security Requirements

The program baseline applies (`doc/arch/quality/verification-baseline.md`);
folds move no data and widen no boundary.

## Acceptance Scenarios

Given the sixty measured findings
When  the census runs
Then  each module has a decision and a reason (FR-001).

Given a private single-caller module
When  it is folded
Then  the caller owns the code and the tests keep their names (FR-002).

Given a module with real callers
When  it is widened
Then  only the used item is exposed (FR-003).

Given a residual module
When  the slice ends
Then  its reason is recorded (FR-004).

Given the finished tree
When  the gate and full verify run
Then  both are green and no retired rule regressed (FR-005).

## Edge Cases

- A fold that would create a `one-type-per-file` finding is recorded, not
  forced.
- A trait module stays; the trait is the surface.
- A test-only helper folds with its test.
- A module used by two adapters widens the one function.

## Observability

No metric, span or log line changes.

## Clarifications

Answered on 2026-12-08.

### Q-1 Why not widen all sixty?

Most public items are already used by the caller chain; exposing more would
duplicate the surface without a caller.

### Q-2 Why is there no ADR?

No cross-layer import moves and no port surface changes; ADR 0014 governs the
moves and ADR 0015 the program.
