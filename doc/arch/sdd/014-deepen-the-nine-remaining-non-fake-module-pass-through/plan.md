# Implementation Plan: Deepen The Nine Remaining Non Fake Module Pass Through

## Overview

Nine non-fake sites, a census, and a measured outcome: five retirements, four
accepted residuals. The detector flags only unit-returning single-statement
forwards; a forward that owns an ordering, an intent or the only write path
stays. ADR 0019 records the census and the reasons; ADR 0015 forbids a
suppression.

The nine fake adapters (`ssh/fake.rs` 6, `rsync/fake/transport.rs` 2,
`sftp/fake.rs` 1) are slice 015 and are not touched.

## Census

`speckit validate --offline --full` emits, for each site:

```
info <file> module.pass-through [D-12]: function only forwards to a field <file>:L1
```

Removal-bisect gave the measured set:

| File | Function | Outcome |
| --- | --- | --- |
| `src/domain/rsync.rs` | `complete`, `fail`, `cancel` | retired: one `terminate(TerminalStatus)` |
| `src/adapters/capability/registry.rs` | `forget_peer` | retired: returns `#[must_use] bool` |
| `src/adapters/lifecycle/cascade.rs` | `drop_session` | retired: inlined into the module tests |
| `src/adapters/clock/fake.rs` | `set` | residual: owns the `Release` store |
| `src/adapters/sftp/russh_sftp_adapter.rs` | `SshHandleRegistry::register` | residual: only write path; inlining exposes the map |
| `src/adapters/subscription/flush_state.rs` | `mark_dirty` | residual: intent name; `add(0)` hides it |
| `src/adapters/subscription/subscriber_lane.rs` | `set_inline_push` | residual: owns the `Release` ordering (P-02) |
| `src/adapters/clock/fake.rs` | `now_ms` | not flagged (value-returning tail) |
| `src/adapters/sftp/russh_sftp_adapter.rs` | `handle_registry` | not flagged (value-returning tail) |

## Technical Approach

### 1. `RsyncSession::terminate` (FR-002, I-2)

Add `TerminalStatus { Completed, Failed, Cancelled }` and
`From<TerminalStatus> for RsyncStatus` in `src/domain/rsync.rs`. Replace
`complete`, `fail` and `cancel` with
`terminate(&self, outcome: TerminalStatus)`; `force_terminal` is deleted and
its CAS loop moves into `terminate`. Callers:
`src/application/rsync_sync.rs:790`, `:797`, `:843`, `:1228` and the three
tests.

### 2. `forget_peer` result and `drop_session` inline (FR-003)

- `forget_peer` -> `pub fn forget_peer(&self, peer_id: &PeerId) -> bool { self.peers.remove(peer_id).is_some() }`
  with `#[must_use]`; the tests assert `true` on a known peer and `false` on
  an unknown one. Callers: `src/adapters/subscription/legacy.rs:865`,
  `src/composition/fixtures.rs:47`.
- Delete `CascadeCoordinator::drop_session`; its three test callers
  (`src/adapters/lifecycle/cascade.rs:351`, `:459`, `:471`) use
  `c.sessions.remove(&s)`. `sweep_reaped_sessions` is not a finding.

### 3. The four residuals (FR-004)

No code change; each keeps its doc comment and ordering:
`FakeClock::set` (`Release`), `SshHandleRegistry::register` (only write
path), `FlushState::mark_dirty` (intent name),
`LaneState::set_inline_push` (`Release`, P-02). Add the 010-convention proof
`inline_lane_counter_tracks_opt_in_and_close_sync` beside the async test; it
calls the unchanged async test.

### 4. Gate (FR-005, FR-006)

`make check`, `make fmt`, `make lint-dev`, `make gates`,
`make dev && make tools-export-check`, full `speckit verify`, and
`speckit validate --offline` twice. `module.pass-through` falls 18 -> 13;
`switch.type-code`, `module.special-general-mix` and the eight 013 sites stay
zero. `name.hard-to-describe` rises by one (the new test name). Report every
moved or renamed test.

## Decisions

### D-1 Census first

The rule reports a file. No edit lands until the function is proved flagged.

### D-2 `TerminalStatus` is narrower than `RsyncStatus`

`terminate` accepts only terminal states, so the invalid call is
unrepresentable; `From` converts to the storage type.

### D-3 A residual owns a contract

A `Release` ordering, an intent name or the only write path justifies the
hop. The four residuals are recorded, not forced.

### D-4 Fakes are slice 015

Production and fixture paths get separate reviews.

## File Map

| File | Requirement |
| --- | --- |
| `src/domain/rsync.rs`, `src/application/rsync_sync.rs` | FR-002 |
| `src/adapters/capability/registry.rs`, `src/adapters/lifecycle/cascade.rs`, `src/adapters/subscription/legacy.rs`, `src/composition/fixtures.rs` | FR-003 |
| `src/adapters/subscription/subscriber_lane.rs` (proof only) | FR-004 |
| `doc/arch/adr/0019-...md`, `doc/arch/sdd/014-.../`, the feature file | FR-004 to FR-006 |

## Verification Plan

Per commit, dev profile, `CARGO_BUILD_JOBS=4`: `make check`, `make fmt`,
`make lint-dev`, the slice nextest filter, `make gates`,
`speckit validate --offline`. After the last commit: `make dev && make
tools-export-check`, full `speckit verify`, two validate runs. Navigation uses
`documentSymbol` and `findReferences`.

No release build, no install, no signing (P-07). No dependency moves.

## Constitution

- **P-01** — types stay in their layers.
- **P-02** — orderings stay inside the type; two residuals depend on it.
- **P-03** — no panic is added.
- **P-04** — the wire is unchanged.
- **P-05** — no tool or argument changes.
- **P-06** — `make gates` per commit.
- **P-08** — ADR 0019 records the census and residuals.
- **P-09** — en-US.
- **D-05** — deepen, and record what stays.
- **D-12** — one slice, measured commits.

## Rollback

Revert the commits; each restores one file's wrappers and call sites. The
residuals need no rollback.

## Open Decisions

One owner decision at the end of phase R: whether the four residuals justify
keeping the recurrence item red.
