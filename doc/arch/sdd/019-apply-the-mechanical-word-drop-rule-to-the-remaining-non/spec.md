---
id: 01a25463-afca-70ad-aa21-ccc6876886f8
number: 019
slug: apply-the-mechanical-word-drop-rule-to-the-remaining-non
status: implemented
created_at: 2026-12-08T06:42:28.938890412Z
---
# Feature Specification: Apply The Mechanical Word Drop Rule To The Remaining Non-Adapter Tests

Feature: 019-apply-the-mechanical-word-drop-rule-to-the-remaining-non
Created: 2026-12-08

Slice 019 is the non-adapter remainder of the test-name findings: 284 under
`application` 118, `embed` 85, `infra` 75 and `composition` 6. The rule is
already fixed by 018 and the roadmap: keep a rename only when the new word
list is the old one in the same order with only filler words (`test`, `the`,
`a`, `an`, `is`, `are`, `does`, `when`, `with`, `for`, `of`, `to`,
`returns`) or the module-redundant subject prefix removed. No synonyms, no
reordering, no abbreviations. Cited tests keep their names.

Lean format; no ADR; test bodies, attributes and runtimes do not change.
A name that was renamed in an earlier slice but is still flagged is out of
scope.

## Why

- The mechanical rule is predictable and keeps what a test proves.
- 018 showed that synonym renames erase the behavior.
- Cited names are an index; they stay.
- The remainder is small enough to finish the rule in one slice.

## Measured groups

| Group | Findings |
| --- | ---: |
| `src/application/` | 118 |
| `src/embed/` | 85 |
| `src/infra/` | 75 |
| `src/composition/` | 6 |

## Behavior after the feature

1. The census records each flagged name, its citation status and the decision
   under the mechanical rule; the checker from 018 runs over it.
2. A name whose filler or module prefix can drop is renamed; the body is
   untouched and every citation moves in the same commit.
3. A cited name stays unless the mechanical rule alone produces the new name;
   the cited list is the residual set.
4. `no-abbreviation` and `name.vague` do not increase.
5. Measured: 284 flagged, 9 kept, 275 residuals (77 cited, 87 no filler,
   100 still above the detector, 11 production). The rule is closed for test
   names; `no-abbreviation` and `name.vague` stay unchanged; total 887 -> 878.

## Invariants

- **I-1** Only `#[cfg(test)]` functions in the named modules are edited.
- **I-2** Body, attribute and runtime are byte-identical.
- **I-3** A renamed citation is requalified; full `speckit verify` is 0/0.
- **I-4** The mechanical rule is the only judge; a synonym rename is reverted.
- **I-5** No suppression (ADR 0015).

## User Stories

- As a maintainer, I want the remaining long test names shortened by the
  same rule, so that the result is predictable.
- As a reviewer, I want cited names to stay, so that the corpus index is
  stable.

## Out of Scope

- Adapter tests; 018 closed them.
- Production names; 017 closed them.
- Renamed-but-unflagged names.

## Functional Requirements

### FR-001 Census and checker

Record each finding, citation status and decision in `plan.md`; run the 018
checker over the result.

**Acceptance.**
The census has every finding; the checker reports zero violations; validate
green.

### FR-002 Apply the mechanical renames

Rename only where the rule produces the name; keep the body; move every
citation.

**Acceptance.**
The renamed tests pass; full `speckit verify` 0/0.

### FR-003 Record residuals and prove the gate

Every residual carries its reason (cited, or no filler to drop). Run `make
gates`, `make dev && make tools-export-check` (no diff), full verify and two
`speckit validate --offline` runs; record the count.

**Acceptance.**
Full verify 0/0; no `#[allow]`/`#[expect]`; no new missing item.

## Security Requirements

The program baseline applies (`doc/arch/quality/verification-baseline.md`);
test renames move no data.

## Acceptance Scenarios

Given the non-adapter findings
When  the census and checker run
Then  every name has a decision and zero violations (FR-001).

Given a name with a droppable filler or prefix
When  it is renamed
Then  the body is identical and its citations move (FR-002).

Given the finished tree
When  the gate and full verify run
Then  both are green and the residuals are recorded (FR-003).

## Edge Cases

- A cited name stays even when a filler could drop.
- A `_sync` wrapper keeps its sibling's stem.
- A name with no filler word stays.
- A name already shortened by 018 is not re-opened.

## Observability

No metric, span or log line changes.

## Clarifications

Answered on 2026-12-08.

### Q-1 Why no ADR?

Test-only renames; the rule is already recorded in the roadmap and 018 plan.
