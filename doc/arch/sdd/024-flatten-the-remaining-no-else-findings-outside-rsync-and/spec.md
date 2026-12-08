---
id: 01a255e9-cfd5-7686-b3d1-abc1abdd0708
number: 024
slug: flatten-the-remaining-no-else-findings-outside-rsync-and
status: implemented
created_at: 2026-12-08T13:48:36.181971994Z
---
# Feature Specification: Flatten The Remaining No Else Findings Outside Rsync And Sftp

Feature: 024-flatten-the-remaining-no-else-findings-outside-rsync-and
Created: 2026-12-08

F-07 slice 3: the 85 `calisthenics-code.no-else` findings outside
`src/adapters/rsync` and `src/adapters/sftp`. The residual policy is 023's:
R1 symmetric value expression, R2 an arm carrying an `.await` or `?` that
would move, R3 a loop tail/cleanup that would duplicate, R4 a boolean chain;
plus `cfg`-mirrored branches and test code.

The 020-023 acceptance set applies in full (worked example: `doc/arch/sdd/023-flatten-the-no-else-findings-in-the-rsync-and-sftp-adapters/plan.md`). Focused suites: ssh,
subscription, infra/mcp, embed.

## Why

- The remaining two live branches are the smell; an early form removes one.
- Some `else` is the clearer expression; the rule is a smell, not a ban.
- 023 showed the residual classes; this slice reuses them unchanged.
- 85 sites are one sitting with the classes already fixed.

## Measured groups

| Area | Findings |
| --- | ---: |
| `src/infra/mcp/` | 32 |
| `src/adapters/ssh/` | 18 |
| `src/application/` | 12 |
| `src/embed/` | 6 |
| `src/adapters/subscription/` | 5 |
| `src/adapters/output_stream/` | 3 |
| `src/adapters/config/` | 2 |
| `src/adapters/serial/` | 2 |
| `src/adapters/auth/` | 1 |
| `src/adapters/connect_flight/` | 1 |
| `src/adapters/lifecycle/` | 1 |
| `src/composition/` | 1 |
| `src/ports/` | 1 |

## Behavior after the feature

1. The census is committed in `plan.md` per site with the decision and, for a
   residual, the class.
2. A flatter form lands only when equal or clearer; the behavior and error
   mapping are kept.
3. No visibility widening of any kind; no new `allow`/`expect`; no schema
   change.
4. No behavior, wire, error, default or rendered line changes; a moved test
   requalifies its citation.
5. Every retired rule keeps its count; `branch.else` is watched.
6. Measured: 42 flattened, 43 residuals (R1 32, R2 6, R3 1, R4 2, test 1, macro 1);
   no-else 120 -> 78; retired rules unchanged. Per-rule totals are on
   master and branch.

## Invariants

See the 023 invariants
(`doc/arch/sdd/023-flatten-the-no-else-findings-in-the-rsync-and-sftp-adapters/spec.md`);
the extra here is the focused suites and the full 020-023 proof set.

## User Stories

- As a reader, I want the happy path without a second branch.
- As a reviewer, I want the residual class, so that a symmetric expression
  stays.
- As a reviewer, I want the focused suites, so that the touched areas are
  covered.

## Out of Scope

- rsync and sftp; 023 closed them.
- Type moves; F-06 closed them.

## Functional Requirements

### FR-001 Commit the census

Record every site with its decision and residual class in `plan.md`.

**Acceptance.**
The plan has 85 rows; validate green.

### FR-002 Flatten with the equal-or-clearer rule

Apply early return, guard, `let ... else` or `match`; keep behavior and error
mapping.

**Acceptance.**
The tests pass; `branch.else` does not rise; `make gates`.

### FR-003 Full proof

The full 020-023 set plus the focused suites (ssh, subscription, infra/mcp,
embed). Every command exits 0; no retired rule rose.

**Acceptance.**
Full verify 0/0; no suppression; no new missing item.

## Security Requirements

The program baseline applies (`doc/arch/quality/verification-baseline.md`);
the flatten keeps the same error mapping and guard drops.

## Acceptance Scenarios

See the 023 acceptance scenarios (`doc/arch/sdd/023-flatten-the-no-else-findings-in-the-rsync-and-sftp-adapters/spec.md`); the same shapes apply, with the focused suites.

## Edge Cases

See the 023 edge cases (`doc/arch/sdd/023-flatten-the-no-else-findings-in-the-rsync-and-sftp-adapters/spec.md`); the four classes and the `cfg`/`let-else` checks apply unchanged.

## Observability

No metric, span or log line changes.

## Clarifications

Answered on 2026-12-08.

### Q-1 Why one feature?

The residual classes are fixed and the areas are small; 85 sites fit one
review.
