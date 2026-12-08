# Implementation Plan: Restore The Windows Build Broken By Feature 020

## Overview

Nine cfg moves and six Windows-only lints. Unix behavior is unchanged; the
gates go back onto the unix-only imports and items, and come off the neutral
ones whose `not(unix)` body already exists. No ADR.

## Technical Approach

1. `src/adapters/ssh/internal/auth/chain.rs:22`: remove the gate on
   `Strategy`; keep the MAINTAINERS acknowledgement note for the auth file.
2. `src/embed/signals.rs:21`: gate the `tokio::signal::unix` import; `:26`:
   remove the gate on `spawn_signal_listener`.
3. `src/adapters/rsync/wire/flist.rs:72`: gate `MetadataExt`; `:86`: remove
   the gate on `FLIST_TOP_LEVEL`; `:1891`: gate the test `PermissionsExt`.
4. `src/adapters/rsync/wire/receiver.rs:67,70,71,79`: gate the unix-only
   imports; `:82`: remove the gate on `ITEM_TRANSFER`; `:1465`: gate the test
   `PermissionsExt`.
5. Lints: `missing_const_for_fn` on `flist.rs` `pick_mode`/`pick_uid`/
   `pick_gid` and `receiver.rs` `not(unix)` `apply_mode_bits`; `unused_async`
   on `receiver.rs` `not(unix)` `create_symlink` (use `std::future::ready` or
   drop `async`); `absolute_paths` at `auth/agent_auth.rs:116`.
6. CI: ops-lead resolves `python3` at `.github/workflows/ci.yml:123`.

## Proof

- `AWS_LC_SYS_NO_ASM=1 cargo check --target x86_64-pc-windows-gnu` (lib) and
  the same with `--all-targets --all-features`: 0 errors.
- `AWS_LC_SYS_NO_ASM=1 cargo clippy --target x86_64-pc-windows-gnu
  --all-features -- -D warnings` (dev profile): clean.
- `make gates` on Linux; full `speckit verify`; `make tools-export-check`
  unchanged; validate twice.
- No new `allow`/`expect`; any exception named in the task tick.

## File Map

| File | Requirement |
| --- | --- |
| the five sites above | FR-001, FR-002 |
| `.github/workflows/ci.yml` | FR-004 (ops-lead) |
| `doc/arch/sdd/026-.../`, the feature file | FR-003 |

## Constitution

P-01, P-04, P-06, P-09, D-07; no suppression (ADR 0015).

## Rollback

Revert the cfg attributes; the pre-020 shape returns.

## Evidence

- Windows `x86_64-pc-windows-gnu` check lib and all-targets/all-features: 0 errors (re-run by the coordinator).
- Windows clippy `--all-features -- -D warnings`: clean.
- Linux gates 2,732 tests green; all-features, no-default, e2e-vm green; catalogue unchanged; verify 209/209; allow/expect 169 = master (src).
- Extra sites found by the compiler: five unix-only test imports in `receiver.rs`; two pre-existing all-features clippy lints fixed (`connect_session.rs` rest pattern x3, `channel_mux.rs` nested or-pattern).
- CI: `ci.yml` Python step resolves `py -3`/`python` on Windows and `python3` elsewhere (proved only by the next CI run).
- Auth change is cfg-only; the MAINTAINERS acknowledgement is requested from the owner.

## Open Items

- All-targets clippy `-D warnings` is red on every platform: 1,048 `forbidden_lint_groups` from test `#[allow]` under the workspace `forbid` (~90 test lints). Pre-existing; the CI step is `continue-on-error`.
- macOS cross-check is blocked by cmake.

## Open Decisions

None; the site list is measured.
