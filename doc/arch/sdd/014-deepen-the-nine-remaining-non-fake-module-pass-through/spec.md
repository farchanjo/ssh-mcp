---
id: 01a253d3-06c4-7386-a833-298f448473d1
number: 014
slug: deepen-the-nine-remaining-non-fake-module-pass-through
status: implemented
created_at: 2026-12-08T04:04:28.484170959Z
---
# Feature Specification: Deepen The Nine Remaining Non Fake Module Pass Through

Feature: 014-deepen-the-nine-remaining-non-fake-module-pass-through
Created: 2026-12-08

F-03b of the code-quality program is the eighteen `module.pass-through`
findings left after feature 013. They span unrelated layers, so the slice
splits: this feature takes the nine non-fake sites, and a follow-up feature
takes the nine fake-adapter sites. The rule is still recurrent; 013 retired
eight and left `complete`/`fail`/`cancel` in `src/domain/rsync.rs`.

The rule reports a file, not a symbol. A census by removal-bisect established
which function each finding names and, just as important, which forwards are
the right design. Five sites are retired; four are accepted residuals with
recorded reasons; two candidates the detector ignores are left untouched. The
owner decides at the end of phase R whether the four residuals justify
keeping the recurrence item red.

## Why

- `complete`, `fail` and `cancel` are three names for one terminal CAS loop;
  one `terminate(TerminalStatus)` states the decision and keeps the status
  vocabulary in the domain.
- `forget_peer` performs one map removal; returning `bool` makes the result
  observable and the method more than a forward.
- `CascadeCoordinator::drop_session` has only test callers; inlining it
  removes a public hop.
- Four flagged forwards own a real contract: `FakeClock::set` and
  `LaneState::set_inline_push` own a `Release` store (P-02); `mark_dirty` is
  an intent-named API that `add(0)` would hide;
  `SshHandleRegistry::register` is the only write path and inlining it would
  expose the map.
- The detector flags only unit-returning single-statement forwards, so
  `FakeClock::now_ms` and `RusshSftpAdapter::handle_registry` are not
  findings and stay.

## Behavior after the feature

1. The census is recorded: five flagged sites retired, four flagged sites
   accepted as residuals with reasons, two candidates confirmed unflagged and
   untouched.
2. `RsyncSession::terminate(&self, target: TerminalStatus)` replaces
   `complete`, `fail` and `cancel`. `TerminalStatus { Completed, Failed,
   Cancelled }` is a domain enum with `From<TerminalStatus> for RsyncStatus`;
   `force_terminal` is deleted; its CAS loop moves into `terminate`.
3. `CapabilityRegistry::forget_peer` returns `#[must_use] bool` from
   `remove(...).is_some()`; the tests assert it.
4. `CascadeCoordinator::drop_session` is inlined into the module's tests.
5. The four residuals stay and are recorded in ADR 0019 and the roadmap with
   their reasons: `FakeClock::set`, `SshHandleRegistry::register`,
   `FlushState::mark_dirty`, `LaneState::set_inline_push`.
6. `FakeClock::now_ms` and `RusshSftpAdapter::handle_registry` are not
   findings and do not change.
7. No behavior, wire, error, default or rendered line changes. No
   `#[allow]`/`#[expect]` is added. A new `_sync` proof,
   `inline_lane_counter_tracks_opt_in_and_close_sync`, follows the 010
   convention.
8. The repo total falls 18 -> 13: five retired, four non-fake residuals, nine
   fake sites left for slice 015.

## Invariants

- **I-1** The census names five retirements and four residuals; no other
  function is edited.
- **I-2** Every ordering stays inside the type that owns it (`Acquire` read,
  `Release` store).
- **I-3** A test's runtime flavor, worker count and `start_paused` do not
  change; the new sync proof wraps the async test.
- **I-4** The wire is byte-identical (P-04).
- **I-5** No `#[allow]`/`#[expect]` (ADR 0015).
- **I-6** Every moved or renamed test is reported so corpus citations can be
  requalified before landing.

## User Stories

- As a maintainer, I want one `terminate` with a status, so that the three
  terminal names collapse.
- As a reviewer, I want the census to distinguish a forward worth keeping
  from a forward worth inlining, so that the code keeps its design.
- As a reviewer, I want the residuals written down, so that a later pass does
  not re-litigate them.

## Out of Scope

- The nine fake-adapter sites (`ssh/fake.rs` 6, `rsync/fake/transport.rs` 2,
  `sftp/fake.rs` 1); they are slice 015.
- Forcing the four residuals to zero.
- Renames (F-05/F-07), primitive wrapping (F-10), one type per file (F-06).
- Any behavior fix.

## Functional Requirements

### FR-001 Census the nine sites before editing

Bisect the function behind each finding and record the measured set in
`plan.md`. The finding text is identical for every site, so the plan quotes
the template once rather than repeating it nine times. A flagged forward that
is the right design stays as an accepted residual with its reason.

**Acceptance.**
`plan.md` carries the finding template, the nine sites, five retirements and
four residuals; no file outside the census list is edited;
`speckit validate --offline` green.

### FR-002 One `RsyncSession::terminate`

Add `TerminalStatus { Completed, Failed, Cancelled }` and
`From<TerminalStatus> for RsyncStatus`; add
`terminate(&self, target: TerminalStatus)`; delete `complete`, `fail` and
`cancel`; update `src/application/rsync_sync.rs` and the tests.

**Acceptance.**
`crate::domain::rsync::tests::complete_lands_terminal_state_idempotently`,
`...::fail_lands_terminal_state_idempotently` and
`...::cancel_lands_terminal_state_idempotently` stay green with their names.

### FR-003 `forget_peer` returns a result; `drop_session` is inlined

`forget_peer` returns `#[must_use] bool`; the tests assert it.
`CascadeCoordinator::drop_session` is inlined at its three test callers.

**Acceptance.**
`crate::adapters::capability::registry::tests::forget_peer_removes_state` and
`crate::adapters::lifecycle::cascade::tests::drop_session_removes_entry` stay
green.

### FR-004 Record the four residuals

`FakeClock::set`, `SshHandleRegistry::register`, `FlushState::mark_dirty` and
`LaneState::set_inline_push` stay, each with its reason in ADR 0019 and the
roadmap. `now_ms` and `handle_registry` stay as unflagged code.

**Acceptance.**
`crate::adapters::clock::fake::tests::set_resets_now_ms` and
`crate::adapters::subscription::flush_state::tests::mark_dirty_alone_is_pending_work`
stay green; ADR 0019 lists all four residuals with reasons.

### FR-005 No behavior or wire change and no new suppression

No tool, argument, response line, structured key, status value, URI, error
code or default moves. `make tools-export-check` exits 0 with no diff.

**Acceptance.**
`crate::infra::mcp::render::connection::tests::disconnect_render_emits_block`
stays green; `make gates` is green.

### FR-006 The non-fake slice is measured, not forced to zero

`speckit validate --offline` reports five fewer `module.pass-through`
findings; the repo total falls 18 -> 13, with the four non-fake residuals and
the nine fakes left. The owned test name adds one `name.hard-to-describe`.
No retired rule regresses.

**Acceptance.**
`cargo fmt --all -- --check`, `cargo check --all-features --all-targets`,
`cargo clippy --all-features -- -D warnings`,
`cargo nextest run --lib` and
`cargo nextest run --tests --features test-fixtures` exit 0; full
`speckit verify` is 0 failed and 0 unbound; the new
`inline_lane_counter_tracks_opt_in_and_close_sync` binds FR-006.

## Security Requirements

- **Data sensitivity/classification.** No new data class; the moved values are
  a terminal status, a peer id and a session id.
- **Authentication/authorization.** No change; the capability registry keeps
  its semantics.
- **Input validation.** Unchanged.
- **Cryptography in transit/at rest.** Untouched.
- **Logging/audit.** No log line changes.
- **Error-handling information exposure.** No error path changes.

## Acceptance Scenarios

Given the nine measured findings
When  the census runs
Then  five are retired and four are recorded as residuals (FR-001).

Given the three terminal helpers
When  they are replaced
Then  one `terminate` takes a `TerminalStatus` (FR-002).

Given `forget_peer` and `drop_session`
When  they are deepened
Then  the removal result is returned and the test helper is inlined (FR-003).

Given the four flagged residuals
When  the slice ends
Then  each keeps its reason in the record (FR-004).

Given the finished tree
When  the gate and catalogue check run
Then  both are green and the wire is unchanged (FR-005).

Given the finished tree
When  validate and the full verify run
Then  the repo has five fewer pass-through findings and the fakes remain
      (FR-006).

## Edge Cases

- `forget_peer` on an unknown peer returns `false`; the test asserts it.
- `terminate` with the current status is idempotent by construction: the loop
  returns when the observed status is terminal.
- `drop_session` is inlined only in tests; `sweep_reaped_sessions` is not a
  finding and stays.
- The four residuals keep their exact orderings and doc comments.
- A candidate the detector ignores is not edited.

## Observability

No metric, span or log line changes. Orderings are unchanged.

## Crew

- agent: spec-lead
  skills: ssh-mcp-dev, system-internals, protocols
- agent: implement-lead
  skills: ssh-mcp-dev, rust-lints, rust-idioms, tokio-concurrency, testing

## Clarifications

Answered on 2026-12-08.

### Q-1 Why split F-03b?

Eighteen sites span the domain, six adapter trees and three fake adapters. One
feature would mix production and fixture code; two keep each review to one
kind.

### Q-2 Why `TerminalStatus` instead of `RsyncStatus`?

`terminate` accepts only terminal states, so the smaller enum makes the
invalid call unrepresentable; `From` converts to the storage type.

### Q-3 Why keep four flagged forwards?

Each owns a contract: two a `Release` ordering, one an intent name, one the
only write path. Inlining would move the contract to callers or expose a map.

### Q-4 Does the recurrence clear?

Not yet. Five sites retire; four non-fake residuals and nine fakes remain.
The owner decides at the end of phase R whether the residual policy is
acceptable.
