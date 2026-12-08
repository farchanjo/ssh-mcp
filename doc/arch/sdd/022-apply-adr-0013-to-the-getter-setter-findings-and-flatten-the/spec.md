---
id: 01a255c2-74d4-75f7-bc3b-23513f972c4c
number: 022
slug: apply-adr-0013-to-the-getter-setter-findings-and-flatten-the
status: implemented
created_at: 2026-12-08T13:05:36.980346509Z
---
# Feature Specification: Apply ADR 0013 To Getter-Setter Names And Flatten Nesting

Feature: 022-apply-adr-0013-to-the-getter-setter-findings-and-flatten-the
Created: 2026-12-08

F-07 of the roadmap, first half: `calisthenics-code.getter-setter` 28 and
`calisthenics-code.nesting-depth` 25. ADR 0013 is the accepted policy for the
renames (noun form; the rmcp `ServerHandler` methods `get_info`/`get_prompt`
are permanent residuals). Nesting is flattened by early return or extraction.
`no-else` (158) follows as slice 023 because 211 findings are not one sitting.

No type moves here, so no `pub mod`/visibility widening. The 020/021 proof set
applies unchanged.

## Why

- A noun says the value; `get_`/`set_` adds a word.
- Deep nesting multiplies the states a reader holds.
- The port renames are already decided by ADR 0013.
- The rmcp trait names cannot change.
- Two rules fit one review; `no-else` does not.

## Measured groups

| Rule | adapters | application | infra | embed | ports | Total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `getter-setter` | 13 | 7 | 4 | 0 | 4 | 28 |
| `nesting-depth` | 18 | 6 | 0 | 1 | 0 | 25 |

## Behavior after the feature

1. The census is committed in `plan.md` per site with the decision.
2. A first-party `get_*`/`set_*` becomes a noun; the rmcp trait methods stay
   and are residuals; a test name that encodes the method moves with it.
3. A nested block returns early or extracts a named helper; the extracted
   helper stays private.
4. No visibility widening of any kind: field, function, constant or module.
   No new `allow`/`expect`; no schema change.
5. No behavior, wire, error, default or rendered line changes.
6. Every renamed test requalifies its citation; full `speckit verify` is 0/0.
7. Measured: getter-setter 28 -> 2 (rmcp residuals), nesting-depth 25 -> 0.
   Watched rules unchanged. No retired rule rose.

## Invariants

- **I-1** Only censused sites are edited; the census is committed first.
- **I-2** No widening; no new `allow`/`expect`.
- **I-3** A renamed test requalifies every citation.
- **I-4** No retired rule rises; wire, schema and tools-export unchanged.
- **I-5** Every write stays inside the feature worktree.

## User Stories

- As a reader, I want a noun where the value is named.
- As a reviewer, I want the early return, so that the happy path is shallow.
- As a reviewer, I want the rmcp exceptions listed, so that they are not
  re-argued.

## Out of Scope

- `no-else`; slice 023.
- Type moves; F-06 closed them.
- Wire renames.

## Functional Requirements

### FR-001 Commit the census

Record every getter-setter and nesting site with its decision in `plan.md`.

**Acceptance.**
The plan has 53 rows; validate green.

### FR-002 Rename the getter-setter sites

Apply ADR 0013: noun form, `findReferences` per site; the rmcp methods stay as
residuals; a moved test name moves its citation.

**Acceptance.**
`findReferences` clean; no new `no-abbreviation`/`name.vague`; `make gates`.

### FR-003 Flatten the nesting sites

Return early or extract a private helper; the helper stays private.

**Acceptance.**
The tests pass; nesting-depth is zero in the slice; `make gates`.

### FR-004 Full proof

`make gates`, `cargo check --no-default-features` (lib, all-targets with
test-fixtures), `cargo check --all-targets --all-features`, the e2e-vm check,
the Windows type-check against master's pre-existing set, `cargo doc
--no-deps` against baseline, `make tools-export-check` unchanged, full
`speckit verify` 0/0, two `speckit validate --offline` runs; widening check 0;
allow/expect not above master; per-rule totals measured.

**Acceptance.**
Every command exits 0; no retired rule rose.

## Security Requirements

The program baseline applies (`doc/arch/quality/verification-baseline.md`);
renames and extraction keep visibility and layer.

## Acceptance Scenarios

Given the 53 measured sites
When  the census is committed
Then  every site has a decision (FR-001).

Given a getter-setter site
When  it is renamed
Then  the rmcp methods stay and citations move (FR-002).

Given a nesting site
When  it is flattened
Then  the helper stays private (FR-003).

Given the finished tree
When  the full proof runs
Then  every command is green and no retired rule rose (FR-004).

## Edge Cases

- `get_info`/`get_prompt` are residuals.
- A `set_*` on a port trait is inside ADR 0013.
- An extracted helper used once stays private.
- A test name citing a renamed method moves with its citation.

## Observability

No metric, span or log line changes.

## Clarifications

Answered on 2026-12-08.

### Q-1 Why is `no-else` separate?

158 sites; the two rules here are 53 and reviewable together.
