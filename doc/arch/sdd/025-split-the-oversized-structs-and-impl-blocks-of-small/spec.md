---
id: 01a255fa-25a6-77d9-a84f-d634007f43f4
number: 025
slug: split-the-oversized-structs-and-impl-blocks-of-small
status: implemented
created_at: 2026-12-08T14:06:26.726674967Z
---
# Feature Specification: Split The Oversized Structs And Impl Blocks

Feature: 025-split-the-oversized-structs-and-impl-blocks-of-small
Created: 2026-12-08

F-08 first half: `calisthenics-code.small-entities`, 175 findings — 67
structs over seven fields, 15 block-shaped structs and 93 impl blocks over 50
lines. The fix is extraction of a coherent value object or a split along
responsibility. The second half (`two-instance-variables`, 64) follows in 026.

Three conflict classes are residuals by policy, not changes:

- **Wire DTOs** under `src/infra/mcp/args/**` and `results.rs`: extracting a
  field changes the published schema. ADR 0011 governs; a wrapper that keeps
  the schema is a separate decision.
- **`UseCases`** (`src/composition/mod.rs`): 37 fields; ADR 0012 already
  decides the six-group split and is the only accepted shape.
- **Hot-path state** (P-02): an extraction may not add a lock or move an
  atomic; a changed `ArcSwap`/atomic shape ships a loom note.

No new ADR; ADR 0011, 0012 and 0015 govern. No owner decision is needed
before code.

## Why

- A type over seven fields is read end to end.
- An impl over 50 lines hides its responsibilities.
- The wire and the hot path constrain what may move.
- The rule is recurrent; the extraction is the fix.

## Measured groups

| Area | Findings |
| --- | ---: |
| application | 35 |
| infra (mcp) | 34 |
| rsync | 23 |
| subscription | 22 |
| ssh | 13 |
| domain | 8 |
| sftp | 8 |
| repo | 6 |
| lifecycle | 5 |
| config | 4 |
| composition | 3 |
| notifier | 3 |
| ports | 3 |
| serial | 3 |
| embed | 2 |
| auth | 1 |
| capability | 1 |
| output_stream | 1 |
| **Total** | **175** |

## Behavior after the feature

1. The census is committed in `plan.md` per site with the decision and, for a
   residual, the class (wire, UseCases, hot path, or no coherent extraction).
2. A struct over seven fields extracts a coherent value object; an impl over
   50 lines splits by responsibility.
3. No visibility widening of any kind; no new `allow`/`expect`; no schema
   change (`tools-export-check` unchanged).
4. No behavior, wire, error, default or rendered line changes; a moved test
   requalifies its citation.
5. Retired rules hold: nesting 0, getter-setter 2, one-type 54, shallow 68,
   pass-through 13, mix 0, switch 0. A new `one-type-per-file` or
   `module.shallow` finding is recorded.
6. Per-rule totals are measured on master and branch. Measured: 6 changes
   (application 2, domain 2, rsync 1, subscription 1), 169 residuals; the
   kept extractions are `MuxCounters`, `TransportSelector`, `RsyncCounters`
   and `RsyncEntry.meta`. Totals: small-entities 175 -> 173, one-type
   54 -> 53, wrap 545 -> 540, function.long 584 -> 583, shallow 68 -> 69,
   two-instance 64 -> 65; allow/expect 175 = master.

## Invariants

See the 024 invariants
(`doc/arch/sdd/024-flatten-the-remaining-no-else-findings-outside-rsync-and/spec.md`);
extra here: wire DTOs and `UseCases` stay unless ADR 0011/0012 says
otherwise, and hot-path extraction keeps P-02.

## User Stories

- As a reader, I want a type under eight fields.
- As a reviewer, I want the wire and hot-path residuals listed, so that the
  schema and the lock-free rule are safe.

## Out of Scope

- `two-instance-variables`; 026.
- Wire renames.

## Functional Requirements

### FR-001 Commit the census

Record every site with its decision and residual class in `plan.md`.

**Acceptance.**
The plan has 175 rows; validate green.

### FR-002 Extract or split

Extract a coherent value object for a wide struct; split an impl by
responsibility; keep behavior and visibility.

**Acceptance.**
The tests pass; `make gates`; no new `no-abbreviation`/`name.vague`.

### FR-003 Full proof

The full 020-024 set: gate, no-default-features (lib, all-targets with
test-fixtures), all-features, e2e-vm, Windows equal to master, doc baseline,
catalogue, full verify 0/0, validate twice, widening check 0, allow/expect
not above master, per-rule totals on master and branch, focused suites for
the touched areas.

**Acceptance.**
Every command exits 0; no retired rule rose.

## Security Requirements

The program baseline applies (`doc/arch/quality/verification-baseline.md`);
hot-path extraction keeps the lock-free shape.

## Acceptance Scenarios

Given the 175 measured sites
When  the census is committed
Then  every site has a decision and every residual a class (FR-001).

Given a wide struct or long impl
When  it is extracted or split
Then  the behavior is equal and the tests pass (FR-002).

Given the finished tree
When  the full proof runs
Then  every command is green and no retired rule rose (FR-003).

## Edge Cases

- A wire DTO stays unless a schema-preserving wrapper is proved.
- `UseCases` follows ADR 0012.
- A hot-path extraction keeps the atomic and adds no lock.
- A struct with no coherent extraction is a residual.

## Observability

No metric, span or log line changes.

## Clarifications

Answered on 2026-12-08.

### Q-1 Why is `two-instance-variables` separate?

64 sites and a different fix (state extraction); the two rules do not share a
census.
