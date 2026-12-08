---
id: 01a256a4-9c3e-732b-a59f-cd668ccf62c8
number: 026
slug: restore-the-windows-build-broken-by-feature-020-by-re-gating
status: implemented
created_at: 2026-12-08T17:12:38.206050128Z
---
# Feature Specification: Restore The Windows Build Broken By Feature 020

Feature: 026-restore-the-windows-build-broken-by-feature-020-by-re-gating
Created: 2026-12-08

Feature 020 (commit `328d0f81`) moved `#[cfg(unix)]` attributes off unix-only
imports onto platform-neutral items, and `4c1f3fc` hoisted unix-only imports
to module scope ungated. Every Windows build has failed since: CI run
48032221628 is the first red, 48077407141 reports 20 errors; v7.2.0 at
`9f2f9c0` was green.

This feature restores the gates and clears the six Windows-only clippy lints
that predate 020. Unix behavior is unchanged; Windows regains the documented
`not(unix)` stubs.

No ADR: adapters and embed only, no port or wire change. The auth file change
is a cfg attribute only and needs the MAINTAINERS acknowledgement in the
working agreement.

## Sites

| File | Line | Change |
| --- | ---: | --- |
| `src/adapters/ssh/internal/auth/chain.rs` | 22 | remove `#[cfg(unix)]` from `Strategy` |
| `src/embed/signals.rs` | 21 | gate the `tokio::signal::unix` import |
| `src/embed/signals.rs` | 26 | remove the gate on `spawn_signal_listener` (its `not(unix)` body exists) |
| `src/adapters/rsync/wire/flist.rs` | 72 | gate the `MetadataExt` import |
| `src/adapters/rsync/wire/flist.rs` | 86 | remove the gate on `FLIST_TOP_LEVEL` |
| `src/adapters/rsync/wire/flist.rs` | 1891 | gate the test `PermissionsExt` import |
| `src/adapters/rsync/wire/receiver.rs` | 67, 70, 71, 79 | gate the unix-only imports |
| `src/adapters/rsync/wire/receiver.rs` | 82 | remove the gate on `ITEM_TRANSFER` |
| `src/adapters/rsync/wire/receiver.rs` | 1465 | gate the test `PermissionsExt` import |

Windows-only clippy (pre-existing): `missing_const_for_fn` on
`flist.rs` `pick_mode`/`pick_uid`/`pick_gid` and `receiver.rs`
`not(unix)` `apply_mode_bits`; `unused_async` on `receiver.rs` `not(unix)`
`create_symlink`; `absolute_paths` at
`src/adapters/ssh/internal/auth/agent_auth.rs:116`.

CI: `.github/workflows/ci.yml:123` fails on the self-hosted runner because
`python3` is absent; ops-lead resolves the interpreter.

## Why

- The Windows target must compile.
- The stubs already exist; only the gates are wrong.
- The lints would fail the Windows clippy job even after the build.
- Unix behavior must not move.

## Behavior after the feature

1. The gates match the platform: unix-only imports and items are gated; the
   neutral items are not.
2. Unix tests and behavior are unchanged.
3. The six lints are fixed without a new `allow`/`expect` where a cfg split or
   `std::future::ready` form exists; an unavoidable exception is named in the
   plan.
4. The Windows type-check and clippy both pass with 0 errors.
5. The CI Windows job resolves `python3` (ops-lead) and goes green.

## Invariants

- **I-1** Only the sites above change; unix behavior is byte-identical.
- **I-2** No new `allow`/`expect` unless the plan names it and justifies it.
- **I-3** No port or wire change; `tools-export-check` unchanged.
- **I-4** `make gates` stays green on Linux.
- **I-5** The auth cfg change carries the MAINTAINERS acknowledgement note.

## User Stories

- As a Windows contributor, I want the crate to compile and lint.
- As a reviewer, I want the gates on the right items, so that the stubs stay.
- As a maintainer, I want the unix behavior untouched.

## Out of Scope

- New Windows behavior beyond the existing stubs.
- Dependency changes.

## Functional Requirements

### FR-001 Restore the cfg gates

Apply the nine cfg changes in the table so unix-only items are gated and the
neutral items are not.

**Acceptance.**
The Windows type-check compiles lib and all-targets.

### FR-002 Fix the six Windows-only lints

Use a cfg split or `std::future::ready`; any `allow` is named and justified.

**Acceptance.**
`cargo clippy --target x86_64-pc-windows-gnu --all-features -- -D warnings`
(dev profile) is clean.

### FR-003 Prove both platforms

`AWS_LC_SYS_NO_ASM=1 cargo check --target x86_64-pc-windows-gnu` for lib and
`--all-targets --all-features` with 0 errors; `make gates` on Linux; full
`speckit verify`; `make tools-export-check` unchanged.

**Acceptance.**
Every command exits 0.

### FR-004 CI

The Windows job resolves `python3` and is green after push (ops-lead).

**Acceptance.**
The CI Windows jobs pass.

## Security Requirements

The program baseline applies (`doc/arch/quality/verification-baseline.md`);
the auth change is a cfg attribute only and is called out for the MAINTAINERS
acknowledgement.

## Acceptance Scenarios

Given the nine measured sites
When  the gates are restored
Then  the Windows type-check compiles both target sets (FR-001).

Given the six pre-existing lints
When  they are fixed
Then  Windows clippy is clean without a new suppression (FR-002).

Given both platforms
When  the proofs run
Then  Linux gates stay green and Windows is clean (FR-003).

Given the pushed branch
When  CI runs
Then  the Windows jobs pass (FR-004).

## Edge Cases

- A `not(unix)` body already exists; only its gate is removed.
- A test-only `PermissionsExt` import is gated like its production sibling.
- `std::future::ready` replaces an `async` fn where `unused_async` fires.

## Observability

No metric, span or log line changes.

## Clarifications

Answered on 2026-12-08.

### Q-1 Why no ADR?

Adapters and embed only; no port or wire surface moves.
