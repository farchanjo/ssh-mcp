---
id: 01a253ac-76b3-7777-86d7-b52eeccf7a7a
number: 013
slug: remove-the-eleven-module-pass-through-forwards-in-the-domain
status: implemented
created_at: 2026-12-08T03:22:21.235279594Z
---
# Feature Specification: Remove The Eleven Module Pass Through Forwards In The Domain

Feature: 013-remove-the-eleven-module-pass-through-forwards-in-the-domain
Created: 2026-12-08

Eleven methods only forward to a field, and `module.pass-through` reports each
of them: seven in `src/domain/rsync.rs` (`RsyncSession::id`,
`session_id`, `with_files_total`, `with_bytes_total`, `record_file_done`,
`record_file_deleted`, `record_file_failed`), two in
`src/domain/session.rs` (`SessionEntity::set_last_health_check`,
`set_healthy`) and two in `src/ports/connect_flight.rs`
(`FlightLeader::succeed`, `fail`). Each doubles the call path for no decision.

This is F-03a of the code-quality program
(`doc/arch/quality/code-quality-roadmap.md`) and the third recurrence item.
It is a call-path change only: no byte, wire, error, default or rendered line
moves. ADR 0015 forbids a new suppression; ADR 0014 does not apply because no
file moves.

## Why

- `id` and `session_id` return a field; a caller can read the field.
- `with_files_total` and `with_bytes_total` are always called together; one
  `plan_totals(files, bytes)` states the pair and keeps the ordering inside
  the type.
- `record_file_done`, `record_file_deleted` and `record_file_failed` are the
  three arms of one event; one `record(FileOutcome)` keeps the `AcqRel`
  decision in the type.
- `set_last_health_check` and `set_healthy` always run together at one call
  site; one `health_probe(at, healthy)` states the pair.
- `succeed` and `fail` are a two-way choice on the leader outcome; one
  `publish(outcome)` states the choice.
- The rule is recurrent. Removing the forwards makes the type surface honest
  and shortens the next feature's read.

## Behavior after the feature

1. `RsyncSession` keeps its counter atomics private. `plan_totals(files,
   bytes)` owns the two `Release` stores and `record(FileOutcome)` owns the
   `AcqRel` increments; `record_file_done` folds into `FileOutcome::Done`
   even though the rule did not flag it. The `id`/`session_id` accessors stay
   (the rule did not flag them either). `status` stays a method because it
   decodes the byte; `snapshot` stays because it assembles a read model;
   `complete`, `fail` and `cancel` stay because they delegate to
   `force_terminal` and are F-03b's three residual sites.
2. `SessionEntity` replaces the two setters with
   `health_probe(&mut self, at: DateTime<Utc>, healthy: bool)`; the noun
   keeps `getter-setter` quiet. `with_health` stays for builder-style code.
3. `FlightLeader` replaces `succeed` and `fail` with
   `publish(&self, outcome: Result<&SessionEntity, &DomainError>)`; `Drop`
   keeps publishing the cancellation error through the sink.
4. Every call site and test uses the new field or method. No behavior
   changes: the same atomic operation and the same ordering happen.
5. `speckit validate --offline` reports zero `module.pass-through` findings
   for the eight owned sites on two consecutive runs; the three residual
   sites (`complete`, `fail`, `cancel`) stay and are assigned to F-03b. The
   repo total falls 26 -> 18. No previously retired rule regresses
   (`switch.type-code`, `module.special-general-mix` stay zero).

## Invariants

- **I-1** The eight owned findings are gone; the three residual
  `complete`/`fail`/`cancel` sites remain for F-03b. No method from the eight
  is left behind.
- **I-2** The counter operations keep their orderings (`Release` for the
  planner totals, `AcqRel` for the record helpers).
- **I-3** `RsyncSession` stays `Send + Sync`; no lock is added (P-02).
- **I-4** No `#[allow]`/`#[expect]` is added (ADR 0015).
- **I-5** The wire is byte-identical (P-04): no DTO field or rendered line
  changes.
- **I-6** Every moved or renamed test is reported so the corpus citations can
  be requalified before landing.

## User Stories

- As a maintainer, I want the rsync counters read where they live, so that a
  counter change is one field access instead of two hops.
- As a reviewer, I want the health pair set in one call, so that the two
  probe fields cannot drift.
- As a reviewer, I want the leader outcome published in one call, so that
  success and failure read as one choice.

## Out of Scope

- Wrapping the counter primitives (F-10).
- `RsyncStatus` and `RsyncStats` (no finding).
- The adapter files beyond the call-site edits.
- Any behavior fix.

## Functional Requirements

### FR-001 Inline the `RsyncSession` forwards

Add `FileOutcome` (`Done { bytes_transferred, bytes_skipped }`, `Deleted`,
`Failed`) and two deep methods: `plan_totals(files, bytes)` with two
`Release` stores and `record(FileOutcome)` with the `AcqRel` increments in a
three-arm match. Delete `with_files_total`, `with_bytes_total`,
`record_file_deleted` and `record_file_failed`; fold `record_file_done` into
`FileOutcome::Done` (not a finding, kept as the event's success arm). Keep
the `id`/`session_id` accessors. Update `src/application/rsync_sync.rs`,
`src/adapters/repo/dashmap/rsync.rs` and the module tests. The atomics stay
private; `complete`, `fail` and `cancel` stay for F-03b.

**Acceptance.**
`crate::domain::rsync::tests::with_files_and_bytes_total_publishes_to_snapshot`
and `crate::domain::rsync::tests::record_file_done_accumulates_bytes_and_files`
stay green with their names; `ids_round_trip_through_accessors` keeps its
name; the rule is zero for the file.

### FR-002 One `SessionEntity` health method

Replace `set_last_health_check` and `set_healthy` with
`health_probe(&mut self, at, healthy)`; update
`src/adapters/repo/dashmap/session.rs` and the module tests. The noun avoids
a `getter-setter` finding.

**Acceptance.**
`crate::domain::session::tests::set_last_health_check_overwrites_in_place` and
`...::set_healthy_overwrites_in_place` stay green; the rule is zero for the
file.

### FR-003 One `FlightLeader` publish

Replace `succeed` and `fail` with
`publish(&self, outcome: Result<&SessionEntity, &DomainError>)`; update
`src/application/connect_session.rs` and the adapter tests. `Drop` keeps
calling `self.sink.fail(...)`.

**Acceptance.**
`crate::adapters::connect_flight::tests::leader_publishes_session_to_a_waiting_follower`
and `...::leader_publishes_error_to_every_follower` stay green; the rule is
zero for the file.

### FR-004 No behavior or wire change and no new suppression

No tool name, argument, response line, structured key, status value, resource
URI, error code or default moves. No `#[allow]`/`#[expect]` is added.
`make tools-export-check` exits 0 with no diff.

**Acceptance.**
`crate::infra::mcp::render::connection::tests::disconnect_render_emits_block`
stays green; `make gates` is green.

### FR-005 The recurrence item retires

`speckit validate --offline` reports zero `module.pass-through` findings for
the eight owned sites on two consecutive runs, with exactly the three
residual `complete`/`fail`/`cancel` findings left for F-03b. No previously
retired rule regresses. `speckit missing --offline` drops the item after the
50-run window.

**Acceptance.**
`cargo fmt --all -- --check`, `cargo check --all-features --all-targets`,
`cargo clippy --all-features -- -D warnings`,
`cargo nextest run --lib` and
`cargo nextest run --tests --features test-fixtures` exit 0; full
`speckit verify` is 0 failed and 0 unbound.

## Security Requirements

- **Data sensitivity/classification.** No new data class. The moved values are
  rsync counters, health probe fields and a session reference; none is secret.
- **Authentication/authorization.** No change. The flight guard keeps its
  publication semantics and `Drop` still cancels.
- **Input validation.** Unchanged; the methods took no untrusted input beyond
  the counters.
- **Cryptography in transit/at rest.** Untouched.
- **Logging/audit.** No log line is added or removed.
- **Error-handling information exposure.** The cancellation error is
  unchanged.

## Acceptance Scenarios

Given the rsync counters
When  the forwards are deepened
Then  `plan_totals` owns the stores and `record` owns the increments (FR-001).

Given the two health probe fields
When  the setter pair is replaced
Then  one `health_probe` writes both (FR-002).

Given a leader outcome
When  it is published
Then  one `publish` routes success and failure (FR-003).

Given the finished tree
When  the gate and the catalogue check run
Then  both are green and the wire is unchanged (FR-004).

Given the finished tree
When  validate runs twice
Then  the rule is zero in the three files and retired rules stay zero (FR-005).

## Edge Cases

- `record(FileOutcome::Done { bytes_transferred: 0, bytes_skipped: 0 })`
  still increments `files_done`; the test pins it.
- The planner totals keep `Release`; the record arms keep `AcqRel`.
- The atomics stay private; only `id`/`session_id` become fields.
- The leader `Drop` still publishes `ConnectFailed("connect cancelled")`.
- A test name that mentions `accessors` or `set_*` keeps its name; only the
  body changes.
- `snapshot` stays a method; its seven `Acquire` loads do not move.

## Observability

No metric, span or log line changes. The counter ordering is the same.

## Crew

- agent: spec-lead
  skills: ssh-mcp-dev, system-internals, protocols
- agent: implement-lead
  skills: ssh-mcp-dev, rust-lints, rust-idioms, tokio-concurrency, testing

## Clarifications

Answered on 2026-12-08 from the feature worktree.

### Q-1 Why do `id`/`session_id` keep accessors?

The rule did not flag them. They return a newtype by reference, so the field
would add nothing; F-07 owns their names. The counters carry a
memory-ordering contract; keeping them private behind `plan_totals`/`record`
keeps that contract in one place (P-02).

### Q-2 Why does `record_file_done` go too?

Its body is three `fetch_add` calls with no decision. `record(FileOutcome)`
names the event and keeps the `AcqRel` decision inside the type; the `Done`
arm still updates the same three counters.

### Q-3 Why not keep `succeed`/`fail` and add logic?

They are the two arms of one `Result`; `publish` states that in the signature.
`Drop` still uses the sink directly.

### Q-4 Does the field exposure change serde?

No. `RsyncSession` is not serialized; `RsyncStats` is the serialized read
model and keeps its shape. `FileOutcome` is not serialized either.
