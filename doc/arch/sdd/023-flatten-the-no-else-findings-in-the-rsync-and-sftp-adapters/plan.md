# Implementation Plan: Flatten The No Else Findings In The Rsync And Sftp Adapters

## Overview

72 sites (rsync 53, sftp 19). Early return, guard, `let ... else` or `match`
where equal or clearer; symmetric value expressions, `cfg` mirrors and
guard/cleanup-sensitive sites stay as residuals. Slice 024 takes the rest.
No ADR.

**Measured outcome.** 37 changed (rsync 24, sftp 13); 35 residuals (R1 symmetric value 19, R2 await/`?` moved 10, R3 duplicate tail 4, R4 boolean chain 2). no-else 157 -> 120; in scope 72 -> 35. `branch.else` 0; retired rules unchanged. Gates green (2,465 / 2,728); all checks green; Windows 16 = master; doc 86 = master; allow/expect 173 = master; catalogue unchanged; verify 199/199; focused suites rsync 311, sftp 178, chaos_rsync 16, v7_rsync_smoke 9.

## Census

`speckit validate --offline --full` emits one line per site. Record file,
line, decision, form or reason in `plan.md` first.

Decision rules:

- **Flatten** when the early form is equal or clearer and keeps the error
  mapping.
- **Residual** for a symmetric value `if/else`, a `cfg` mirror, a site where
  the return would duplicate cleanup or move an `.await`/guard drop, and test
  code the rule counts, with the reason class.
- A multi-line `let-else` is checked against `branch.else`.

## Proof

The full 020-022 set: gate, no-default-features (lib, all-targets with
test-fixtures), all-features, e2e-vm, Windows against master's 16, doc
baseline, catalogue, full verify 0/0, validate twice, widening check 0,
allow/expect not above master, per-rule totals on master and branch, absolute
writes inside the worktree.

## File Map

| File | Requirement |
| --- | --- |
| the 72 censused files | FR-001, FR-002 |
| `doc/arch/sdd/023-.../`, the feature file | FR-003 |

## Constitution

P-01, P-04, P-06, P-09, D-05, D-12, ADR 0015.

## Rollback

Revert a flatten; the branch returns.

## Open Decisions

None; the census decides each site.

## Final Census

# Census 023 - no-else in the rsync and sftp adapters

Base: `ebdef8b` (master). Policy: ADR 0015, feature 023 spec/plan.
Measured with `speckit validate --offline --full`: rsync 53, sftp 19, 72 total.
Line numbers are the base revision.

Decision classes: **flatten** (early return / guard / `continue` / `match`,
equal or clearer) and **residual** with a reason class:

- R1 symmetric value expression, both arms short.
- R2 value expression with `.await` or `?` in an arm (a guard would move the
  suspension point or the error edge).
- R3 early return would duplicate the tail value (loop/tuple tail).
- R4 value chain over booleans.

| # | Site | Shape | Decision |
| ---: | --- | --- | --- |
| 1 | src/adapters/rsync/sftp/comparator.rs:179 | value if/else in `depth` | flatten: guard return 0 |
| 2 | src/adapters/rsync/sftp/fake.rs:231 | value if/else in `join` | flatten: guard return |
| 3 | src/adapters/rsync/sftp/fake.rs:239 | `let prefix = if/else` | residual R1 |
| 4 | src/adapters/rsync/sftp/fake.rs:245 | value if/else in `child_name` | flatten: guard return None |
| 5 | src/adapters/rsync/sftp/fake.rs:259 | struct field `if/else` (mode) | residual R1 |
| 6 | src/adapters/rsync/sftp/fake.rs:264 | struct field `if/else` (mtime) | residual R1 |
| 7 | src/adapters/rsync/sftp/fake.rs:269 | struct field `if/else` (uid) | residual R1 |
| 8 | src/adapters/rsync/sftp/fake.rs:274 | struct field `if/else` (gid) | residual R1 |
| 9 | src/adapters/rsync/sftp/mod.rs:1202 | `let outcome = if/else`, await both arms | residual R2 |
| 10 | src/adapters/rsync/sftp/mod.rs:1241 | value if/else in `join_root` | flatten: guard return |
| 11 | src/adapters/rsync/sftp/mod.rs:1243 | value if/else in `join_root` | flatten: guard return |
| 12 | src/adapters/rsync/sftp/sftp_walker.rs:114 | value if/else-if over bools | residual R4 |
| 13 | src/adapters/rsync/sftp/sftp_walker.rs:116 | value if/else-if over bools | residual R4 |
| 14 | src/adapters/rsync/sftp/sftp_walker.rs:121 | `let link_target = if/else`, await arm | residual R2 |
| 15 | src/adapters/rsync/sftp/sftp_walker.rs:140 | value if/else in `join_abs` | flatten: guard return |
| 16 | src/adapters/rsync/sftp/sftp_walker.rs:148 | value if/else in `join_rel` | flatten: guard return |
| 17 | src/adapters/rsync/wire/blocks.rs:295 | `let last_len = if/else` | residual R1 |
| 18 | src/adapters/rsync/wire/flist.rs:519 | statement `else if let` in `assemble_varlong_bytes` | flatten: guard return for `extra == 0` |
| 19 | src/adapters/rsync/wire/flist.rs:559 | statement `else if` in `encode_varint` | residual R3 |
| 20 | src/adapters/rsync/wire/flist.rs:565 | statement `else if let` in `encode_varint` | residual R3 |
| 21 | src/adapters/rsync/wire/flist.rs:639 | statement `else if` in `encode_varlong` | residual R3 |
| 22 | src/adapters/rsync/wire/flist.rs:645 | statement `else if let` in `encode_varlong` | residual R3 |
| 23 | src/adapters/rsync/wire/flist.rs:834 | `let mode = if/else`, await + `?` arm | residual R2 |
| 24 | src/adapters/rsync/wire/flist.rs:1091 | `let prefix = if/else`, await arm | residual R2 |
| 25 | src/adapters/rsync/wire/flist.rs:1096 | `let remainder = if/else`, await + block arm | residual R2 |
| 26 | src/adapters/rsync/wire/flist.rs:1765 | value if/else in `pick_uid` | flatten: guard return |
| 27 | src/adapters/rsync/wire/flist.rs:1775 | value if/else in `pick_gid` | flatten: guard return |
| 28 | src/adapters/rsync/wire/flist.rs:1834 | value if/else in `walk_mode_default` | flatten: guard return |
| 29 | src/adapters/rsync/wire/hash.rs:273 | value if/else returning `Self` | flatten: guard return |
| 30 | src/adapters/rsync/wire/io.rs:473 | statement if/else, log macros | flatten: guard return `Ok(())` |
| 31 | src/adapters/rsync/wire/match_.rs:317 | `let last_len = if/else` | residual R1 |
| 32 | src/adapters/rsync/wire/match_.rs:626 | `let tail_len = if/else`, `?` arm | residual R2 |
| 33 | src/adapters/rsync/wire/match_.rs:632 | `let len = if/else` | residual R1 |
| 34 | src/adapters/rsync/wire/mod.rs:393 | `let filters_arg = if/else` Option | residual R1 |
| 35 | src/adapters/rsync/wire/mod.rs:763 | value if/else in `trailing_slash_path` | flatten: guard return |
| 36 | src/adapters/rsync/wire/mod.rs:928 | const fn `else if` | flatten: guard return |
| 37 | src/adapters/rsync/wire/mod.rs:930 | const fn `else if` | flatten: guard return |
| 38 | src/adapters/rsync/wire/mod.rs:932 | const fn `else` | flatten: trailing literal |
| 39 | src/adapters/rsync/wire/ndx.rs:104 | `let (head, neg) = if/else`, await arm | residual R2 |
| 40 | src/adapters/rsync/wire/ndx.rs:129 | `let prev = if/else` | residual R1 |
| 41 | src/adapters/rsync/wire/ndx.rs:141 | statement if/else with side effects | flatten: guard return |
| 42 | src/adapters/rsync/wire/ndx.rs:162 | `let prev = if/else` | residual R1 |
| 43 | src/adapters/rsync/wire/ndx.rs:206 | `let (positive, prev) = if/else` with side effects | residual R1 |
| 44 | src/adapters/rsync/wire/receiver.rs:732 | `let _ = if/else`, await both arms | residual R2 |
| 45 | src/adapters/rsync/wire/receiver.rs:816 | value if/else in `map` closure | residual R1 |
| 46 | src/adapters/rsync/wire/receiver.rs:906 | statement if/else push | flatten: guard continue |
| 47 | src/adapters/rsync/wire/receiver.rs:1196 | statement if/else, await both arms | residual R2 |
| 48 | src/adapters/rsync/wire/receiver.rs:1220 | statement `else if` in sparse loop | flatten: two guards |
| 49 | src/adapters/rsync/wire/sender.rs:556 | `let len = if/else`, await + block arm | residual R2 |
| 50 | src/adapters/rsync/wire/session.rs:304 | const fn `else if` | flatten: guard return |
| 51 | src/adapters/rsync/wire/session.rs:306 | const fn `else if` | flatten: guard return |
| 52 | src/adapters/rsync/wire/session.rs:308 | const fn `else` | flatten: trailing literal |
| 53 | src/adapters/rsync/wire/tokens.rs:78 | tail value if/else, await both arms | flatten: guard return |
| 54 | src/adapters/sftp/fake.rs:291 | value if/else in closure | residual R1 |
| 55 | src/adapters/sftp/fake.rs:304 | value if/else in closure | residual R1 |
| 56 | src/adapters/sftp/fake.rs:317 | value if/else in closure | residual R1 |
| 57 | src/adapters/sftp/fake.rs:446 | `let entity = if/else` | residual R1 |
| 58 | src/adapters/sftp/fake.rs:451 | tail value if/else | residual R1 |
| 59 | src/adapters/sftp/internal/sftp.rs:105 | `else if` in code table | flatten: early return |
| 60 | src/adapters/sftp/internal/sftp.rs:107 | `else if` in code table | flatten: early return |
| 61 | src/adapters/sftp/internal/sftp.rs:109 | `else if` in code table | flatten: early return |
| 62 | src/adapters/sftp/internal/sftp.rs:116 | `else if` in code table | flatten: early return |
| 63 | src/adapters/sftp/internal/sftp.rs:118 | `else if` in code table | flatten: early return |
| 64 | src/adapters/sftp/internal/sftp.rs:122 | `else if` in code table | flatten: early return |
| 65 | src/adapters/sftp/internal/sftp.rs:124 | `else if` in code table | flatten: early return |
| 66 | src/adapters/sftp/internal/sftp.rs:130 | final `else` in code table | flatten: trailing value |
| 67 | src/adapters/sftp/internal/sftp.rs:290 | statement if/else push | flatten: guard continue |
| 68 | src/adapters/sftp/internal/sftp.rs:354 | value if/else returning `Result` | flatten: guard return `Ok(())` |
| 69 | src/adapters/sftp/internal/sftp.rs:536 | value if/else in `Err` arm | flatten: guard return `Ok(0)` |
| 70 | src/adapters/sftp/internal/sftp.rs:655 | value if/else in `resolve_local_path` | flatten: guard return |
| 71 | src/adapters/sftp/rsync_fs_impl.rs:273 | `let flags = if/else` | residual R1 |
| 72 | src/adapters/sftp/russh_sftp_adapter.rs:928 | tail value if/else | flatten: guard return |

Totals: flatten 37, residual 35 (R1 19, R2 10, R3 4, R4 2). No new
`allow`/`expect`, no visibility widening, no schema change, tests unchanged.

Follow-up slice: `doc/arch/sdd/024-flatten-the-remaining-no-else-findings-outside-rsync-and/plan.md`.
