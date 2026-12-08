# Implementation Plan: Remove The Eleven Module Pass Through Forwards In The Domain

## Overview

Eleven forwarding methods, three files, three commits. `RsyncSession` exposes
its fields; `SessionEntity` gets one health setter; `FlightLeader` gets one
publish method. The atomic operations and their orderings do not move.

The work is confined to `src/domain/rsync.rs`, `src/domain/session.rs`,
`src/ports/connect_flight.rs`, their four call-site files and the corpus.
`research.md` is not created. ADR 0018 is the record; ADR 0015 forbids a new
suppression.

## Technical Approach

### 1. `RsyncSession` (FR-001, I-1, I-2, I-3)

The counters stay private. Add `FileOutcome` to `src/domain/rsync.rs`:

```rust
pub enum FileOutcome {
    Done { bytes_transferred: u64, bytes_skipped: u64 },
    Deleted,
    Failed,
}
```

Add two deep methods that own the ordering: `plan_totals(files, bytes)` with
two `Ordering::Release` stores, and `record(FileOutcome)` with the
`Ordering::AcqRel` increments in a three-arm match. Delete
`with_files_total` (`:220`), `with_bytes_total` (`:225`),
`record_file_done` (`:233`), `record_file_deleted` (`:242`) and
`record_file_failed` (`:247`). Make the `id` (`:206`) and `session_id`
(`:212`) newtype fields public and delete the two accessors; both are
`RsyncId`/`SessionId` newtypes and neither is read-only by invariant.

Call-site rewrites:

- `src/application/rsync_sync.rs:868-869` ->
  `session.plan_totals(*files_planned, *bytes_planned);`
- `src/application/rsync_sync.rs:876-878` ->
  `session.record(FileOutcome::Done { bytes_transferred: *bytes_transferred,
  bytes_skipped: *bytes_skipped })`, `session.record(FileOutcome::Done {
  bytes_transferred: 0, bytes_skipped: 0 })` for the skipped arm (it still
  increments `files_done`), and `session.record(FileOutcome::Failed)`.
- `src/adapters/repo/dashmap/rsync.rs:339`, `:342` ->
  `entity.plan_totals(7, 0)` and `entity.record(FileOutcome::Done { .. })`.
- The domain tests at `src/domain/rsync.rs:392-498` -> `plan_totals` and
  `record` with the matching outcome; the `Deleted` outcome is covered here
  even though no production caller emits it today.

`status`, `snapshot`, `transition`, `complete`, `fail`, `cancel` and
`force_terminal` stay. Doc links to the deleted methods become field/outcome
links.

Scratch check (temporary module, removed): the deepened shapes fire none of
`module.pass-through`, `getter-setter` or `nesting-depth`. It still fires the
later rules `one-type-per-file`, `small-entities` and `two-instance-variables`,
which own their own slices. The three residual `complete`/`fail`/`cancel`
forwards are F-03b's and are not touched here.

### 2. `SessionEntity` (FR-002, I-1)

Replace `set_last_health_check` (`src/domain/session.rs:68`) and
`set_healthy` (`:77`) with:

```rust
pub const fn health_probe(&mut self, at: DateTime<Utc>, healthy: bool) {
    self.last_health_check = Some(at);
    self.healthy = Some(healthy);
}
```

The noun is deliberate: `set_health` fires `getter-setter`. The site
`src/adapters/repo/dashmap/session.rs:104-105` becomes one
`entry.health_probe(at, healthy);`. The tests at `src/domain/session.rs:126`,
`:133`, `:135` call `health_probe`. `with_health` stays.

### 3. `FlightLeader` (FR-003, I-1)

Replace `succeed` (`src/ports/connect_flight.rs:72`) and `fail` (`:78`) with:

```rust
pub fn publish(&self, outcome: Result<&SessionEntity, &DomainError>) {
    match outcome {
        Ok(session) => self.sink.succeed(session),
        Err(error) => self.sink.fail(error),
    }
}
```

Call sites: `src/application/connect_session.rs:258`, `:265`, `:273`, `:275`
and the adapter tests `src/adapters/connect_flight/mod.rs:212`, `:234`,
`:289`. `Drop` keeps `self.sink.fail(...)`. The trait is unchanged.

### 4. Gate (FR-004, FR-005)

After the three commits: `make check`, `make fmt`, `make lint-dev`,
`make gates`, `make dev && make tools-export-check`, full
`speckit verify` (0 failed, 0 unbound), and `speckit validate --offline`
twice. The rule must be zero in the three files on both runs and the retired
rules (`switch.type-code`, `module.special-general-mix`) must stay zero. The
implementer reports every moved or renamed test so the corpus citations can be
requalified before landing.

## Decisions

### D-1 Deepen the counter surface

The atomics stay private: `plan_totals` owns the `Release` stores and
`record(FileOutcome)` owns the `AcqRel` increments. The type keeps its
ordering contract and a later invariant has one home. The `id`/`session_id`
accessors stay because the rule did not flag them; `record_file_done` folds
into `FileOutcome::Done` as the success arm.

### D-2 One health method, noun form

The two probe fields are written together everywhere; one method states the
pair and prevents drift. The name is `health_probe`, not `set_health`, so
`getter-setter` does not fire.

### D-3 One publish method

`succeed`/`fail` are the two arms of one `Result`; `publish` states the
choice. `Drop` keeps the sink call.

### D-4 Three commits

One per file, smallest blast radius first (rsync, session, flight). Each
carries its tests and its gate.

## File Map

| File | Requirement |
| --- | --- |
| `src/domain/rsync.rs` | FR-001 |
| `src/application/rsync_sync.rs`, `src/adapters/repo/dashmap/rsync.rs` | FR-001 call sites |
| `src/domain/session.rs`, `src/adapters/repo/dashmap/session.rs` | FR-002 |
| `src/ports/connect_flight.rs`, `src/application/connect_session.rs`, `src/adapters/connect_flight/mod.rs` | FR-003 |
| `doc/arch/adr/0018-...md`, `doc/arch/sdd/013-.../`, the feature file | FR-004, FR-005 |

## Verification Plan

Per commit, in the dev profile, `CARGO_BUILD_JOBS=4`:

1. `make check`
2. `make fmt`
3. `make lint-dev`
4. `cargo nextest run --lib <slice filter>`
5. `make gates`
6. `speckit validate --offline`

After the last commit: `make dev && make tools-export-check`, full
`speckit verify`, and two `speckit validate --offline` runs. Navigation uses
`documentSymbol` on each file and `findReferences` on every deleted method.

No release build, no install, no signing (P-07). No dependency moves.

## Constitution

- **P-01** — the types stay in their layers; the trait is unchanged.
- **P-02** — the counters stay `AtomicU64`; no lock is added.
- **P-03** — no `unwrap`/`expect`/`panic!` is added.
- **P-04** — `RsyncSession` is not serialized; the wire is unchanged.
- **P-05** — no tool, argument or default changes.
- **P-06** — `make gates` is the definition of done per commit.
- **P-08** — ADR 0018 records the decision.
- **P-09** — names and documents are en-US.
- **D-05** — the pass-through methods are inlined.
- **D-12** — three small commits, one file each.

## Rollback

Revert the three commits. Each restores one file's methods and its call
sites; no data migration, no configuration key, no wire change.

## Open Decisions

Settled by the 2026-12-08 amendment to ADR 0018: counters stay private behind
`record`/`plan_totals`, the health method is `health_probe`, `id`/`session_id`
are public newtype fields, and `publish` takes the `Result`. None blocks the
plan.
