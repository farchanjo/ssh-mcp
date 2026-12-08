---
id: 01a256d4-9b38-7397-b07e-13992bcf0b61
number: 027
slug: keep-lf-line-endings-in-every-checkout-with-a-root
status: implemented
created_at: 2026-12-08T18:05:03.672122758Z
---
# Feature Specification: Keep LF Line Endings In Every Checkout

Feature: 027-keep-lf-line-endings-in-every-checkout-with-a-root
Created: 2026-12-08

The Windows checkout converts LF to CRLF, so `include_str!`-based record tests
read different bytes there. CI run 48120830426 fails at
`tests\sdd_debouncer_lifetime_records.rs:102` on
`REGISTRY.contains("#[allow(\n    clippy::unwrap_used,")`; the base64 and
`lock_diff` record tests fail on early tries too. The Windows job stops at
2600/2727 and never reaches the Python step.

The fix is a root `.gitattributes` with `* text=auto eol=lf`, plus `binary`
for any binary asset or fixture that needs it. No test is rewritten to
tolerate CRLF.

No ADR: repository configuration only.

## Why

- A record test compares bytes; the checkout must be byte-identical across
  platforms.
- The Linux content must not change.
- Rewriting tests to normalize CRLF hides the cause.
- The CI Windows job must reach the Python step.

## Behavior after the feature

1. A root `.gitattributes` sets `* text=auto eol=lf`; ops-lead marks any
   binary path under `assets/` or the test fixtures with `binary`.
2. `git ls-files --eol` shows no CRLF in the index and no file content change
   on Linux.
3. The Windows integration run passes and reaches the Python step.
4. No test source changes.

## Invariants

- **I-1** Only `.gitattributes` (and binary markers) change; no test body.
- **I-2** Linux `make gates` is green and unchanged.
- **I-3** The index carries LF, not CRLF, for text files.
- **I-4** No new `allow`/`expect`.

## User Stories

- As a Windows contributor, I want the record tests to read the same bytes as
  on Linux.
- As a reviewer, I want the checkout normalized once, not every test patched.

## Out of Scope

- Test rewrites.
- Any behavior change.

## Functional Requirements

### FR-001 Add the attributes file

Create `.gitattributes` with `* text=auto eol=lf`; mark binary paths.

**Acceptance.**
The file is committed; `git ls-files --eol` shows no CRLF index entry.

### FR-002 Prove both platforms

Linux `make gates` green and unchanged; the next CI Windows Build & test
passes integration and reaches the Python step; full `speckit verify`.

**Acceptance.**
Every command is green; no test changed.

## Security Requirements

The program baseline applies (`doc/arch/quality/verification-baseline.md`);
the change is repository metadata only.

## Acceptance Scenarios

Given a Windows checkout
When  the attributes file is present
Then  the index and working tree are LF and the record tests pass (FR-001).

Given the Linux tree
When  the gate runs
Then  it is green and unchanged (FR-002).

## Edge Cases

- A binary fixture keeps `binary` and is not normalized.
- A file already LF stays byte-identical.
- A path with CRLF in history is normalized once.

## Observability

No metric, span or log line changes.

## Clarifications

Answered on 2026-12-08.

### Q-1 Why no ADR?

Repository configuration only; no port or wire surface.
