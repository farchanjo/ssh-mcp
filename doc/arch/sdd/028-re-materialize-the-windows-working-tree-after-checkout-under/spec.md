---
id: 01a256f1-5a83-770c-82ce-979f09b67001
number: 028
slug: re-materialize-the-windows-working-tree-after-checkout-under
status: implemented
created_at: 2026-12-08T18:36:27.651621111Z
---
# Feature Specification: Re-Materialize The Windows Working Tree After Checkout

Feature: 028-re-materialize-the-windows-working-tree-after-checkout-under
Created: 2026-12-08

The self-hosted Windows runner reuses its workspace. `actions/checkout` runs
`git clean -ffdx`, `git reset --hard HEAD`, fetch and `checkout --force -B
master`, which rewrites only files that changed; every unchanged file keeps
the CRLF bytes written before `.gitattributes` existed. CI run 48127022658
still fails `sdd_debouncer_lifetime_records:102` and
`sdd_direct_dependency_records:76`. Linux and macOS jobs and Windows Quality
are green.

The fix is a Windows-only step after checkout that re-materializes the working
tree under the current attributes, so the job never depends on what earlier
runs left.

No ADR: CI configuration only.

## Why

- A reused workspace is not a clean checkout.
- Record tests compare bytes; the working tree must match the index.
- A Windows-only step keeps the other jobs untouched.
- The index must equal HEAD after the step.

## Behavior after the feature

1. The Windows Build & test job runs, after checkout and only on Windows,
   `git rm -r -q --cached .` then `git reset -q --hard HEAD` (or the
   `git add --renormalize` equivalent that rewrites the working files).
2. `git status --porcelain` is empty after the step.
3. Linux and macOS jobs are unchanged.
4. The Windows integration run passes and reaches the Python step.

## Invariants

- **I-1** The step is gated `if: runner.os == 'Windows'`.
- **I-2** The index equals HEAD after it.
- **I-3** No job other than Windows Build & test changes.
- **I-4** No test is rewritten.

## User Stories

- As a maintainer, I want the Windows job independent of workspace history.
- As a reviewer, I want the step narrow and its post-condition checkable.

## Out of Scope

- Test changes.
- Runner replacement.

## Functional Requirements

### FR-001 Add the Windows re-materialization step

Add the step to the Windows Build & test job after checkout.

**Acceptance.**
`git status --porcelain` is empty after it.

### FR-002 Prove the pipeline

Linux/macOS jobs unchanged; the next CI run's Windows Build & test passes
integration and reaches the Python step; full `speckit verify`.

**Acceptance.**
Every job is green; no test changed.

## Security Requirements

The program baseline applies (`doc/arch/quality/verification-baseline.md`);
CI configuration only.

## Acceptance Scenarios

Given the Windows job
When  checkout finishes
Then  the working tree is re-materialized and the index equals HEAD (FR-001).

Given the other jobs
When  the pipeline runs
Then  they are unchanged and Windows reaches the Python step (FR-002).

## Edge Cases

- A clean workspace re-materializes to the same bytes.
- `git clean -ffdx` runs before the step, so no untracked file survives.
- A failure in the step fails the job, not silently.

## Observability

No metric, span or log line changes.

## Clarifications

Answered on 2026-12-08.

### Q-1 Why no ADR?

CI configuration only; no port or wire surface.
