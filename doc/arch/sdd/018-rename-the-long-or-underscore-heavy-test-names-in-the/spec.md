---
id: 01a25445-98fc-70dc-9add-0c3dc055c344
number: 018
slug: rename-the-long-or-underscore-heavy-test-names-in-the
status: implemented
created_at: 2026-12-08T06:09:37.021005864Z
---
# Feature Specification: Rename The Adapter Test Names

Feature: 018-rename-the-long-or-underscore-heavy-test-names-in-the
Created: 2026-12-08

Slice 018 is the adapter half of the test-name findings. `name.hard-to-describe`
flags function names of 26+ characters or 3+ underscores; a test name is a
behavior sentence, so shortening it can lose what it proves. Many names are
cited by Gherkin `proved by` lines, and a rename forces those citations to
move.

The rule is one feature here, split by layer because ~640 adapter names are
not one sitting. Non-adapter test names follow in slice 019. No ADR: no wire
or port surface changes.

## Why

- A cited test name is an index key; renaming it churns the corpus.
- A test name that still says the behavior is fine even when long.
- The adapter modules hold the bulk of the findings; the rest is small.
- The rule is recurrent; the adapter half is reviewable, the rest is not.

## Measured groups

| Group | Findings |
| --- | ---: |
| `src/adapters/subscription/` | 256 |
| `src/adapters/config/` | 151 |
| `src/adapters/rsync/` | 147 |
| `src/adapters/lifecycle/` | 23 |
| `src/adapters/ssh/` | 21 |
| `src/adapters/serial/` | 17 |
| `src/adapters/notifier/` | 12 |
| other adapters | 13 |

Cited test names are residual by default; the census marks each. A rename
lands only when the new name is clearly better and still says the behavior.

## Behavior after the feature

1. The census records each flagged test name, whether it is cited, and the
   decision.
2. A cited name stays as a residual unless the new name is clearly better;
   then every citation moves in the same commit.
3. A non-cited name is renamed shorter without becoming vague or abbreviated.
4. A test body, attribute and runtime never change. A split is allowed only
   when one test checks two behaviors and the split is a clear win.
5. `no-abbreviation` and `name.vague` do not increase.
6. The owner-accepted rule: keep a rename only when the new word list is the
   old one in the same order with only filler words or the module prefix
   removed; no synonym, reorder or abbreviation; cited tests keep their names.
   Measured: 637 -> 602 (35 kept, 15 unique; 602 residuals). `no-abbreviation`
   and `name.vague` stay unchanged; the total falls 922 -> 887.

## Invariants

- **I-1** Only `#[cfg(test)]` functions in the adapter modules are edited.
- **I-2** A test body, attribute and runtime are byte-identical.
- **I-3** A renamed citation is requalified; full `speckit verify` is 0/0.
- **I-4** A new name is not an abbreviation or a vague word.
- **I-5** No suppression (ADR 0015).

## User Stories

- As a maintainer, I want a cited test name stable, so that the corpus index
  does not churn.
- As a reviewer, I want a shorter name that still proves the behavior.
- As a reviewer, I want the cited list explicit, so that a rename is a
  decision.

## Out of Scope

- Non-adapter test names; slice 019.
- Production names; 017 closed them.
- Test bodies, attributes, runtimes.

## Functional Requirements

### FR-001 Census the adapter test names

Record each flagged name, its citation status and the decision in `plan.md`.

**Acceptance.**
The plan carries every adapter finding and the decision; validate green.

### FR-002 Rename the non-cited names

Rename shorter without losing the behavior; keep the body identical.

**Acceptance.**
The renamed tests pass; no new `no-abbreviation`/`name.vague`.

### FR-003 Rename a cited name only on a clear win

A cited name stays unless the new name is clearly better; then every
citation moves in the same commit.

**Acceptance.**
Full `speckit verify` is 0 failed and 0 unbound.

### FR-004 Record the residuals and prove the gate

Every residual carries its reason (cited, or long but clear). Run `make
gates`, `make dev && make tools-export-check` (no diff), full verify and two
`speckit validate --offline` runs; record the count.

**Acceptance.**
Full verify 0/0; no `#[allow]`/`#[expect]`.

## Security Requirements

The program baseline applies (`doc/arch/quality/verification-baseline.md`);
test renames move no data.

## Acceptance Scenarios

Given the adapter test findings
When  the census runs
Then  each name has a citation status and a decision (FR-001).

Given a non-cited name
When  it is renamed
Then  the body is identical and the test passes (FR-002).

Given a cited name
When  it is renamed
Then  every citation moves and verify is 0/0 (FR-003).

Given the finished tree
When  the gate and full verify run
Then  both are green and the residuals are recorded (FR-004).

## Edge Cases

- A name cited twice moves both citations.
- A `_sync` wrapper cited by a scenario keeps its sibling's new stem.
- A split keeps both new tests green.
- A test name that is long but reads once stays.

## Observability

No metric, span or log line changes.

## Clarifications

Answered on 2026-12-08.

### Q-1 Why are cited names residual by default?

The citation is a stable index; a rename is only worth the churn when the new
name is clearly better.

### Q-2 Why split adapters from the rest?

About 640 adapter names are not one sitting; the non-adapter set is small and
follows.
