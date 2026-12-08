---
id: 01a255da-7380-70b0-aa96-92093cd1cdeb
number: 023
slug: flatten-the-no-else-findings-in-the-rsync-and-sftp-adapters
status: implemented
created_at: 2026-12-08T13:31:49.504378799Z
---
# Feature Specification: Flatten The No Else Findings In The Rsync And Sftp Adapters

Feature: 023-flatten-the-no-else-findings-in-the-rsync-and-sftp-adapters
Created: 2026-12-08

F-07 slice 2: `calisthenics-code.no-else`, 157 findings on master. This slice
takes the rsync (53) and sftp (19) adapters; slice 024 takes ssh, infra and
the rest. The fix is control-flow surgery: early return, guard clause,
`let ... else` or `match`, whichever is equal or clearer.

A residual is right where removing the `else` would hurt: an `if`/`else`
that is an expression producing a value (both arms symmetric), `cfg`-mirrored
branches, code where an early return would duplicate cleanup or move an
`.await`/guard drop, and test code the rule counts.

Watch: a multi-line `let-else` trips `branch.else`. Every retired rule stays
put — nesting-depth 0, getter-setter 2, special-general-mix 0,
switch.type-code 0, one-type 54, shallow 68, pass-through 13.

## Why

- Two live branches in the reader's head is the cost the rule prices.
- An early return removes the second branch from the happy path.
- Some `else` is the clearer expression; the rule is a smell, not a ban.
- Splitting by area keeps 157 reviewable.

## Measured groups

| Area | Findings |
| --- | ---: |
| `src/adapters/rsync/` | 53 |
| `src/adapters/sftp/` | 19 |

## Behavior after the feature

1. The census is committed in `plan.md` per site with the decision.
2. A flatter form lands only when it is equal or clearer; the census records
   why a residual stays.
3. No visibility widening of any kind; no new `allow`/`expect`; no schema
   change.
4. No behavior, wire, error, default or rendered line changes; a moved test
   requalifies its citation.
5. Every retired rule keeps its count; `branch.else` is watched after every
   `let-else`.
6. Measured: 37 changed, 35 residuals (R1 19, R2 10, R3 4, R4 2);
   no-else 157 -> 120, in scope 72 -> 35. `branch.else` 0;
   retired rules unchanged. Per-rule totals are on master and branch.

## Invariants

See the 022 invariants (`doc/arch/sdd/022-apply-adr-0013-to-the-getter-setter-findings-and-flatten-the/spec.md`); the extra here is that `branch.else` is watched after every multi-line `let-else`.

## User Stories

- As a reader, I want the happy path without a second branch.
- As a reviewer, I want the residual reason, so that a symmetric expression
  is not flattened for its own sake.
- As a reviewer, I want the retired-rule counts, so that a flatten does not
  create a new smell.

## Out of Scope

- ssh, infra and other areas; slice 024.
- Type moves; F-06 closed them.

## Functional Requirements

### FR-001 Commit the census

Record every site with its decision and, for a residual, the reason class.

**Acceptance.**
The plan has 72 rows; validate green.

### FR-002 Flatten with the equal-or-clearer rule

Apply early return, guard, `let ... else` or `match`; keep the behavior and
the error mapping.

**Acceptance.**
The tests pass; `branch.else` does not rise; `make gates`.

### FR-003 Full proof

`make gates`, `cargo check --no-default-features` (lib, all-targets with
test-fixtures), `cargo check --all-targets --all-features`, e2e-vm, Windows
against master's 16, `cargo doc --no-deps` against baseline,
`make tools-export-check` unchanged, full `speckit verify` 0/0, two
`speckit validate --offline` runs, widening check 0, allow/expect not above
master, per-rule totals on master and branch.

**Acceptance.**
Every command exits 0; no retired rule rose.

## Security Requirements

The program baseline applies (`doc/arch/quality/verification-baseline.md`);
the flatten keeps the same error mapping and guard drops.

## Acceptance Scenarios

Given the 72 measured sites
When  the census is committed
Then  every site has a decision and every residual a reason (FR-001).

Given a flattenable site
When  it is flattened
Then  the behavior is equal and `branch.else` does not rise (FR-002).

Given the finished tree
When  the full proof runs
Then  every command is green and no retired rule rose (FR-003).

## Edge Cases

- A symmetric value expression stays.
- A `cfg`-mirrored pair stays.
- An early return that would duplicate cleanup is a residual.
- A multi-line `let-else` is checked against `branch.else`.

## Observability

No metric, span or log line changes.

## Clarifications

Answered on 2026-12-08.

### Q-1 Why split?

157 sites in one review is too many; rsync and sftp are 72.
