# Implementation Plan: Census And Resolve The Nine Fake Adapter Module Pass Through

## Overview

Nine fake-adapter findings, a census, and a measured outcome. The fakes are
the `test-fixtures` DSL; a knob that scripts an outcome is usually a residual.
A consolidation lands only where one outcome-enum method shortens the call
site. ADR 0015 forbids a suppression.

**Policy.** A flagged forward that is a readable test knob stays as a recorded
residual with its reason (control knob, intent name or queue mechanic); it is
not inlined to dodge the detector. A consolidation lands only where one
outcome-enum method reads shorter at every call site. The slice is measured,
not promised to zero; the owner decides at the end of phase R whether the
residual set is acceptable.

## Census

`speckit validate --offline --full` emits, for each site:

```
info <file> module.pass-through [D-12]: function only forwards to a field <file>:L1
```

Measured by removal-bisect: all nine are flagged and each removal drops
exactly one finding.

| File | Function | Call sites | Outcome | Reason |
| --- | --- | ---: | --- | --- |
| `src/adapters/ssh/fake.rs` | `queue_health_ok` | 26 | residual | control knob |
| `src/adapters/ssh/fake.rs` | `queue_disconnect_ok` | 3 | residual | control knob |
| `src/adapters/ssh/fake.rs` | `queue_exec_ok` | 0 | residual | control knob |
| `src/adapters/ssh/fake.rs` | `queue_write_ok` | 0 | residual | control knob |
| `src/adapters/ssh/fake.rs` | `queue_close_ok` | 0 | residual | control knob |
| `src/adapters/ssh/fake.rs` | `wait_connect_entries` | 6 | residual | only path to the private `connect_entries` semaphore |
| `src/adapters/rsync/fake/transport.rs` | `queue_recv_end` | 3 | residual | intent name (`End` = `Ok(None)`) |
| `src/adapters/rsync/fake/transport.rs` | `queue_close_ok` | 0 | residual | control knob |
| `src/adapters/sftp/fake.rs` | `queue_cancel_ok` | 0 | residual | control knob |

**Null result.** The consolidated form (`queue_health(HealthOutcome::Ok)`) is
longer at every call site and is still flagged as a plain forward (sftp 1 ->
1); only a redundant `match` body retires it, which is a detector dodge. All
nine stay. The code diff is the three `_sync` proof wrappers only.
`module.pass-through` is 13 -> 13; the per-rule delta is 0.

## Technical Approach

### 1. Census and outcome decision (FR-001, FR-003, I-1, I-2)

For each confirmed function, apply the test:

- If it is one of an `_ok`/`_error` pair that scripts the same outcome enum
  and one enum-taking method reads shorter at every call site, consolidate.
- Otherwise record a residual with its reason: control knob, intent name or
  queue mechanic.

No test may reach a private field as the price of a retirement.

### 2. Consolidation, where justified (FR-002)

A consolidated pair becomes one method taking the outcome enum; every call
site and test updates. The outcome enum stays where it is. If a pair's two
payload types differ too much, it stays.

### 3. Sync proofs (I-3)

Add one `_sync` wrapper beside each cited async test:
`calls_log_records_connect_disconnect_and_health_sync`,
`empty_queue_synthesises_default_outcome_sync`,
`queued_upload_total_bytes_round_trips_into_entity_sync`. Each calls the
unchanged async test; no runtime flavor, worker count or `start_paused`
changes.

### 4. Gate (FR-004, FR-005)

`make check`, `make fmt`, `make lint-dev`, `make gates`,
`make dev && make tools-export-check`, full `speckit verify`, and
`speckit validate --offline` twice. Record the measured pass-through count and
the residuals. `switch.type-code`, `module.special-general-mix` and the 013
sites stay zero. Report every moved or renamed test.

## Decisions

### D-1 Residual by default

The fake's public knob is the fixture DSL. Inlining it exposes queue types to
every test.

### D-2 Consolidation is earned at the call site

One enum-taking method must read shorter; otherwise the pair stays.

### D-3 `_sync` wrappers, unchanged async body

The 010 convention, with no runtime change.

## File Map

| File | Requirement |
| --- | --- |
| `src/adapters/ssh/fake.rs`, `src/adapters/rsync/fake/transport.rs`, `src/adapters/sftp/fake.rs` | FR-001 to FR-003 |
| `doc/arch/sdd/015-.../`, the feature file | FR-003 to FR-005 |

## Verification Plan

Verification follows the 014 plan (`doc/arch/sdd/014-deepen-the-nine-remaining-non-fake-module-pass-through/plan.md`); the measured pass-through count is the only extra.

## Constitution

- **P-01** — the fakes stay in `adapters`.
- **P-02** — no lock or atomic shape changes.
- **P-03** — no panic is added.
- **P-04** — the fakes are off the wire.
- **P-05** — no tool or argument changes.
- **P-06** — `make gates` per commit.
- **P-08** — The plan records the census and residuals.
- **P-09** — en-US.
- **D-05** — deepen, and record what stays.
- **D-12** — one slice.

## Rollback

Revert the commits. A consolidation restores its pair and call sites; a
residual needs no rollback.

## Open Decisions

The census and the call-site test settle each site. The owner decides at the
end of phase R whether the residual set is acceptable.

Program plan context: `doc/arch/sdd/014-deepen-the-nine-remaining-non-fake-module-pass-through/plan.md`.

ADR number 0020 was minted for this feature and retired unused when its policy moved here; it is not reused. The next feature starts at 0021.
