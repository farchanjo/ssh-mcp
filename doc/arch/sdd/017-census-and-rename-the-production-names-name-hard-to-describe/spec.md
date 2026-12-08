---
id: 01a25421-4811-76a1-be15-26f6edd3f310
number: 017
slug: census-and-rename-the-production-names-name-hard-to-describe
status: implemented
created_at: 2026-12-08T05:29:57.00937819Z
---
# Feature Specification: Census And Rename The Production Names

Feature: 017-census-and-rename-the-production-names-name-hard-to-describe
Created: 2026-12-08

`name.hard-to-describe` reports 1,279 names, about 367 in production and 912
in tests. The measured outcome is 351 production renames, 11 production
residuals and 912 test names for slice 018: the total falls 1,279 -> 920,
with `no-abbreviation` and `name.vague` unchanged. The detector flags long or underscore-heavy identifiers: samples
are `shell_max_buffer_size`, `record_then_peer_has` and
`forget_peer_removes_state`. A rename must say the same thing shorter; an
abbreviation trips `no-abbreviation` and a generic word trips `name.vague`.

This is F-05 of the lean program, production half. Tests follow in slice 018.
The wire is frozen: a name that reaches the tool catalogue, an argument, a
response key or a serde field is a residual. A port-surface rename is
cross-layer, so ADR 0021 records the policy.

## Why

- A long name is typed wrong at every call site.
- A shorter name that still says the behavior is a real improvement; a
  detector dodge is not.
- A name long because the function does two things may hide a split; the
  split is in scope only when it is a clear win.
- Wire names are frozen (P-04/P-05); renaming one is a wire change.
- The rule is recurrent; the production half is reviewable, the test half is
  not.

## Behavior after the feature

1. The census records each flagged production name, its kind (binding,
  function, type, field), whether it reaches the wire, and the decision.
2. Non-wire names are renamed shorter without losing meaning; `findReferences`
  updates every call site.
3. A wire name stays and is recorded as a residual with the wire reason.
4. A compound function that reads better split is split; otherwise it is a
  residual with the reason.
5. No behavior, wire, error, default or rendered line changes. No
  `#[allow]`/`#[expect]` is added.
6. The production findings fall 351 -> 11; the 11 residuals are recorded with
their reasons. Test names are slice 018; the total falls 1,279 -> 920.

## Invariants

- **I-1** Only production names are edited; a test name changes only when the
  production item it calls is renamed.
- **I-2** A new name is not an abbreviation and not a vague word.
- **I-3** A wire name is a residual, never renamed.
- **I-4** Every renamed item updates all references in the same commit.
- **I-5** A renamed test requalifies its Gherkin and spec citation; full
  `speckit verify` is 0 failed and 0 unbound before land.
- **I-6** No suppression (ADR 0015).

## User Stories

- As a maintainer, I want a shorter name that still says the behavior, so that
  the call site reads once.
- As a reviewer, I want the wire names listed as residuals, so that a rename
  never breaks a client.
- As a reviewer, I want a compound function recorded, so that a split is a
  decision, not a rename side effect.

## Out of Scope

- Test names that do not call a renamed production item; slice 018.
- Wire renames.
- Any behavior fix.

## Functional Requirements

### FR-001 Census the production findings

Record each flagged production name with its kind, wire reach and decision in
`plan.md`. A rename experiment in the worktree confirms the detector on the
name class.

**Acceptance.**
The plan carries every production finding and the decision; `speckit
validate --offline` green.

### FR-002 Rename the non-wire names

Rename each non-wire name shorter without losing meaning; update every
reference. A name whose behavior is compound is split only when the split is
a clear win, otherwise renamed or residual.

**Acceptance.**
`findReferences` is clean per rename; the affected tests pass; no new
`no-abbreviation` or `name.vague` finding appears.

### FR-003 Record the residuals

Every wire name and every kept compound carries its reason in the plan and
the roadmap.

**Acceptance.**
The plan lists each residual; the roadmap records the count.

### FR-004 Gate and citations

`make gates`, `make dev && make tools-export-check` (no diff), full
`speckit verify` (0 failed, 0 unbound), two `speckit validate --offline` runs.
Every renamed citation is requalified in the same feature.

**Acceptance.**
Full verify 0/0; `crate::infra::mcp::render::connection::tests::disconnect_render_emits_block`
stays green.

## Security Requirements

The program baseline applies (`doc/arch/quality/verification-baseline.md`);
renames move no data and change no boundary.

## Acceptance Scenarios

Given the production findings
When  the census runs
Then  each name has a kind, wire reach and decision (FR-001).

Given a non-wire name
When  it is renamed
Then  every reference is updated and the tests pass (FR-002).

Given a wire name
When  the slice ends
Then  it stays with a residual reason (FR-003).

Given the finished tree
When  the gate and full verify run
Then  both are green and no citation is stale (FR-004).

## Edge Cases

- A serde field is a wire name even when the Rust field is private.
- A tool argument struct field is a wire name.
- A function split must not create a new `module.shallow` or
  `one-type-per-file` finding without a reason.
- A renamed test keeps its assertions.

## Observability

No metric, span or log line changes.

## Clarifications

Answered on 2026-12-08.

### Q-1 Why production first?

367 names are reviewable in one sitting; 912 test names are not.

### Q-2 Why an ADR?

A port method or type rename changes port surface (P-08); ADR 0021 records the
policy and the wire residual rule.
