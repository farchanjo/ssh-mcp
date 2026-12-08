---
id: 01a253f2-1056-758f-a35b-c3e2a445124f
number: 015
slug: census-and-resolve-the-nine-fake-adapter-module-pass-through
status: implemented
created_at: 2026-12-08T04:38:22.550309911Z
---
# Feature Specification: Census And Resolve The Nine Fake Adapter Module Pass Through

Feature: 015-census-and-resolve-the-nine-fake-adapter-module-pass-through
Created: 2026-12-08

Slice 015 is the last nine `module.pass-through` findings: six in
`src/adapters/ssh/fake.rs`, two in `src/adapters/rsync/fake/transport.rs` and
one in `src/adapters/sftp/fake.rs`. The fakes sit behind the `test-fixtures`
feature, and their public methods are the test API many suites call. A forward
there is often a deliberate control knob: it scripts a response or records a
call, and a test that reaches into the fake's internals instead has lost the
fixture's vocabulary.

The rule reports a file, not a symbol, so the feature starts with the same
removal-bisect census as 014. The default is a recorded residual; a
consolidation lands only where it reads better at the call sites.

## Why

- The nine sites are fixture control: queue a scripted outcome, record a
  call, count calls.
- A knob named for the outcome is the fixture's DSL; inlining it pushes
  `Outcome` construction into every test.
- Consolidation was measured, not assumed: the enum form is longer at every
  call site and is still flagged; only a redundant `match` body would retire
  it.
- The rule is recurrent; the measured outcome is nine residuals and zero
  retirements. The owner accepted residuals at the end of phase R.

## Behavior after the feature

1. The census records which of the nine functions the rule flags, with the
   finding template quoted once in `plan.md`.
2. The consolidated enum form was measured and rejected: it is longer at every
   call site and still flagged; only a redundant `match` would retire it.
3. All nine flagged forwards stay as accepted residuals with their reason and
   call count in the plan. The code diff is the three `_sync` proof wrappers.
4. No test runtime flavor, worker count or `start_paused` changes. New sync
   proof wrappers use the 010 `_sync` convention.
5. No behavior, wire, error, default or rendered line changes. No
   `#[allow]`/`#[expect]` is added.
6. The rule count for the slice is measured, not assumed; the residual count
   and the repo total are recorded.

## Invariants

- **I-1** Only functions the census proves flagged are edited.
- **I-2** A fake's public test API keeps a name a test can read; no test
  reaches a private field.
- **I-3** A test's runtime flavor, worker count and `start_paused` do not
  change; a new sync proof wraps the unchanged async test.
- **I-4** The MCP wire is byte-identical (P-04); the fakes are not serialized
  on the wire.
- **I-5** No `#[allow]`/`#[expect]` (ADR 0015).
- **I-6** Every moved or renamed test is reported so corpus citations can be
  requalified before landing.

## User Stories

- As a test author, I want the fake to keep a readable scripting method, so
  that a test states the outcome and not the queue mechanics.
- As a reviewer, I want the census to prove the function, so that no knob is
  inlined to dodge the detector.
- As a reviewer, I want a residual to carry its reason, so that a later pass
  does not re-open it.

## Out of Scope

- Non-fake sites; 014 retired or recorded those.
- Renames (F-05/F-07), primitive wrapping (F-10), one type per file (F-06).
- Any behavior fix.

## Functional Requirements

### FR-001 Census the nine sites before editing

Bisect the function behind each finding and record the measured set in
`plan.md`. The finding text is identical for every site, so the plan quotes
the template once. A flagged forward that is a readable knob stays as an
accepted residual with its reason.

**Acceptance.**
`plan.md` carries the template, the nine sites and the residual list; no file
outside the census list is edited; `speckit validate --offline` green.

### FR-002 Consolidate only where the call site reads better

Measure the consolidated enum form against its call sites. Consolidate only
where it reads shorter; otherwise leave the pair and record the reason. The
measured outcome here is null: every pair stays.

**Acceptance.**
The plan records the call-site count and the null result per site; the
affected tests stay green with their names.

### FR-003 Record the residuals

Every flagged forward that stays carries its reason in the plan and the
roadmap: control knob, intent name, or queue mechanic.

**Acceptance.**
The plan lists each residual with its reason; the roadmap records the final
count.

### FR-004 Gate and catalogue unchanged

See feature 014 FR-005 (`doc/arch/sdd/014-deepen-the-nine-remaining-non-fake-module-pass-through/spec.md`) and P-04/P-05; the same gate applies.

## Security Requirements

The program baseline applies (`doc/arch/quality/verification-baseline.md`); the fakes script the same outcomes and calls.
## Acceptance Scenarios

Given the nine measured findings
When  the census runs
Then  each function is named and only flagged ones are considered (FR-001).

Given a flagged scripting pair
When  it is consolidated
Then  one method takes the outcome enum and the call sites shorten (FR-002).

Given a flagged forward that stays
When  the slice ends
Then  its reason is recorded (FR-003).

Given the finished tree
When  the gate and catalogue check run
Then  both are green and the wire is unchanged (FR-004).

Given the finished tree
When  validate and the full verify run
Then  the measured count is recorded and no retired rule regressed (FR-005).

## Edge Cases

- A pair with two different payload types does not consolidate.
- A `_sync` wrapper calls the async test unchanged.
- A residual keeps its doc comment.
- The `test-fixtures` feature gate stays on every fake module.
- A candidate the census does not flag is not edited.

## Observability

No metric, span or log line changes.

## Clarifications

Answered on 2026-12-08.

### Q-1 Why not consolidate all nine?

Most are queue mechanics with different payloads. A single scripting method
per group would move the outcome enum into every call site, which is longer,
not shorter. The measured form was still flagged, so a `match` body would be
the only way to zero, and that is a detector dodge.

### Q-2 Why keep the knobs public?

They are the fixture DSL. A private field would make every test construct an
`Outcome` and hold a queue type, which is the exposure 014 warned about.

### Q-3 Does the recurrence clear?

No. All nine are residuals; the item stays open by the owner's residual
decision, and the count is 13 with the four 014 residuals.
