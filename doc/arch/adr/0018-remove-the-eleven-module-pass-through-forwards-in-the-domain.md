---
status: accepted
date: 2026-12-08
deciders: [Fabricio Archanjo]
consulted: []
informed: []
---

# Remove the eleven domain pass-through forwards

## Context and Problem Statement

`module.pass-through` reports eleven methods that only forward to a field:
seven on `RsyncSession` (`id`, `session_id`, `with_files_total`,
`with_bytes_total`, `record_file_done`, `record_file_deleted`,
`record_file_failed`), two on `SessionEntity` (`set_last_health_check`,
`set_healthy`) and two on `FlightLeader` (`succeed`, `fail`). Each adds a hop
with no decision. The rule is recurrent; F-03a of the program retires it.

The three types are domain/port types consumed by `application` and
`adapters`. Making a field public is a crate-visible surface change but not a
wire change; no trait is involved except `FlightOutcomeSink`, which is
unchanged.

## Decision Drivers

- Ousterhout's fix: Inline Method or give the wrapper a real responsibility.
- P-02: the counter operations stay `AtomicU64`; no lock is added.
- P-04: the wire is frozen; `RsyncSession` is not serialized.
- ADR 0015: no `#[allow]`/`#[expect]`; the rule reaches zero.
- D-12: one small, reviewable change.
- The counter orderings (`Release` for planner totals, `AcqRel` for the
  record helpers) must survive the inline.

## Considered Options

- **Option A — inline the field access, and give the two multi-field wrappers
  one decision.** Public fields for `RsyncSession`; `set_health(at,
  healthy)` for the probe pair; `publish(outcome)` for the leader result.
- **Option B — keep every method and suppress the rule.** A suppression
  demotes to `info`; the recurrence item keeps firing.
- **Option C — keep the getters, inline only the setters.** Half the
  findings stay.
- **Option D — a counters struct.** Move the seven atomics into
  `RsyncCounters` with methods. It also serves F-09, but it is a second
  decision and a larger change.

## Decision Outcome

Chosen option: **Option A**.

Accepted under the program delegation of ADR 0015.

- `RsyncSession` keeps its counter atomics private. `plan_totals(files,
  bytes)` replaces `with_files_total`/`with_bytes_total` and owns the two
  `Release` stores; `record(FileOutcome)` replaces the three record methods
  and owns the `AcqRel` increments. `id` and `session_id` become public
  newtype fields. `status`, `snapshot`, `complete`, `fail`, `cancel` and
  `transition` stay.
- `SessionEntity` gains `health_probe(&mut self, at: DateTime<Utc>, healthy:
  bool)` and loses the two setters. `with_health` stays.
- `FlightLeader` gains
  `publish(&self, outcome: Result<&SessionEntity, &DomainError>)` and loses
  `succeed` and `fail`. `Drop` keeps calling `self.sink.fail(...)`.
- A test name that mentions `accessors` or `set_*` keeps its name; only the
  body changes.

### Amendment 2026-12-08

The accepted shape deepens the type instead of exposing the atomics:

- The counter atomics stay private. `plan_totals(files, bytes)` owns the two
  `Release` stores; `record(FileOutcome)` with
  `FileOutcome::{Done, Deleted, Failed}` owns the `AcqRel` increments.
- `id` and `session_id` keep their accessors; the rule did not flag them.
- `health_probe(at, healthy)` replaces `set_health`; the noun clears
  `getter-setter`.
- Scratch check in the worktree: this shape fires none of
  `module.pass-through`, `getter-setter` or `nesting-depth`.

### Amendment 2026-12-08 (implementation review)

The measured finding set differs from the premise above: on master the rule
flags `with_files_total`, `with_bytes_total`, `record_file_deleted`,
`record_file_failed`, `complete`, `fail` and `cancel` in `rsync.rs`, the two
session setters and `succeed`/`fail` in `connect_flight.rs` — eleven sites.
It does not flag `id`, `session_id` or `record_file_done`.

- `id`/`session_id` stay accessors; `record_file_done` folds into
  `FileOutcome::Done` as the event's success arm.
- Eight findings are retired. The three residual `complete`/`fail`/`cancel`
  forwards stay and move to F-03b; the repo total falls 26 -> 18.
- `health_probe` and `publish` stay as amended.

### Consequences

- Good: the call path is one hop shorter and the field names are the domain
  vocabulary.
- Good: the probe pair and the leader outcome are each one call, so the two
  parts cannot drift.
- Good: no lock, no allocation and no wire change.
- Bad: `record` takes an enum, so a call site names `FileOutcome` and imports
  it; the three counters are one match arm away.
- Bad: `plan_totals` replaces two named setters with positional arguments; a
  caller can swap them at the call site (both are `u64`).
- Bad: `RsyncSession` still has nine public items; F-09 will consider
  grouping the fields.
- Bad: the three residual `complete`/`fail`/`cancel` forwards stay until
  F-03b; the rule is not at zero in `rsync.rs` after this feature.

### Confirmation

`make check` compiles every target with fixtures; `make gates` is green;
`make dev && make tools-export-check` exits 0 with no diff; full
`speckit verify` is 0 failed and 0 unbound; `speckit validate --offline`
reports zero `module.pass-through` findings for the eight owned sites on two
consecutive runs, with exactly the three residual sites left for F-03b;
no retired rule regresses; no `#[allow]`/`#[expect]` is added.

## Pros and Cons of the Options

- **A** — pros: reaches zero, smallest change, no wire. Cons: public atomics,
  `Ordering` at call sites.
- **B** — pros: no churn. Cons: finding and recurrence stay.
- **C** — pros: smaller diff. Cons: getter findings stay.
- **D** — pros: one counter type. Cons: a second design decision and a wider
  diff before F-09.

## More Information

Related: ADR 0015, D-12, P-02, P-04. Program entry F-03a in
`doc/arch/quality/code-quality-roadmap.md`. Sites: `src/domain/rsync.rs`,
`src/domain/session.rs`, `src/ports/connect_flight.rs`. Call sites:
`src/application/rsync_sync.rs`, `src/application/connect_session.rs`,
`src/adapters/repo/dashmap/rsync.rs`,
`src/adapters/repo/dashmap/session.rs`, `src/adapters/connect_flight/mod.rs`.

## Open Decisions

Settled by the 2026-12-08 amendment: counters stay private behind `record`
and `plan_totals`; `id`/`session_id` are public newtype fields; `publish`
takes `Result<&SessionEntity, &DomainError>`. No question remains open.
