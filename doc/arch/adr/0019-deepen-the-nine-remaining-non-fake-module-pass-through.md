---
status: accepted
date: 2026-12-08
deciders: [Fabricio Archanjo]
consulted: []
informed: []
---

# Deepen the nine non-fake pass-through forwards

## Context and Problem Statement

Feature 013 retired eight `module.pass-through` sites and left three residual
domain forwards (`RsyncSession::complete`, `fail`, `cancel`). Eighteen remain
in total; nine are non-fake adapter and domain sites, nine are fake adapters.
The rule reports a file and a generic message, so the exact function must be
established by a census before any edit.

The nine non-fake sites are `rsync.rs` (the three residuals),
`capability/registry.rs` (`forget_peer`), `clock/fake.rs` (`now_ms`),
`lifecycle/cascade.rs` (`drop_session`),
`sftp/russh_sftp_adapter.rs` (`handle_registry`),
`subscription/flush_state.rs` (`mark_dirty`) and
`subscription/subscriber_lane.rs` (`set_inline_push`). The last three are
candidates until the census confirms them.

## Decision Drivers

- Ousterhout: a deep method earns its name; a forward does not.
- ADR 0015: no suppression; the rule reaches zero in the slice.
- P-02: the atomic orderings stay inside the type.
- P-04: the wire is frozen; none of these types is serialized.
- D-12: nine sites in one reviewable slice; the fakes get their own.
- Lesson from 013: measure the flagged function, never edit to dodge the
  detector.

## Considered Options

- **Option A — census, then deepen each flagged site.** One `terminate`
  replaces the three terminal methods; a removed entry returns `bool`; a load
  or store is inlined; a borrow is inlined.
- **Option B — one feature for all eighteen sites.** Wider review, mixed
  production and fixture code.
- **Option C — keep the wrappers and suppress.** The recurrence stays.
- **Option D — expose private fields.** Rejected in 013 for the counter
  atomics; here only `handle_registry` returns a borrow, so the choice is
  per site.

## Decision Outcome

Chosen option: **Option A**.

Accepted under the program delegation of ADR 0015.

- `RsyncSession::terminate(outcome: TerminalStatus)` replaces `complete`,
  `fail` and `cancel`; `force_terminal` is deleted and its CAS loop moves into
  `terminate`.
- `forget_peer` returns `bool` from `remove(...).is_some()`.
- `now_ms` inlines its `Acquire` load; `drop_session` inlines its `remove`.
- `handle_registry` inlines the borrow; `mark_dirty` folds into `add(0)` at
  its two callers; `set_inline_push` keeps the trait method if `LaneAdmin`
  declares it and loses the inherent wrapper.
- A site the census does not flag is left untouched and recorded as an
  accepted residual with its reason.

### Amendment 2026-12-08 (measured census)

Removal-bisect confirmed the finding shape: the rule flags only
unit-returning single-statement forwards. The measured outcome differs from
the candidate list:

- **Retired (5):** `RsyncSession::complete/fail/cancel` ->
  `terminate(TerminalStatus)` with
  `TerminalStatus { Completed, Failed, Cancelled }` and
  `From<TerminalStatus> for RsyncStatus`; `CapabilityRegistry::forget_peer`
  -> `#[must_use] -> bool` (tests assert it); `drop_session` inlined into the
  cascade tests.
- **Flagged residuals (4), kept:**
  - `FakeClock::set` owns the `Release` store; inlining moves the ordering to
    every test.
  - `SshHandleRegistry::register` is the only write path; inlining exposes the
    map.
  - `FlushState::mark_dirty` is an intent name; `add(0)` hides it.
  - `LaneState::set_inline_push` owns the `Release` ordering (P-02).
- **Not flagged (2), untouched:** `FakeClock::now_ms` and
  `RusshSftpAdapter::handle_registry` (value-returning tails).

The repo total falls 18 -> 13: five retired, four non-fake residuals, nine
fake sites for slice 015. The rule does not clear; the owner decides at the
end of phase R whether the residual policy is acceptable. A new
`inline_lane_counter_tracks_opt_in_and_close_sync` follows the 010 `_sync`
convention and adds one `name.hard-to-describe`.

### Consequences

- Good: the non-fake half clears without touching fixtures.
- Good: the census prevents edits whose only purpose is the detector.
- Good: orderings stay in the type.
- Bad: `terminate` takes a status, so a call site names `TerminalStatus`.
- Bad: `forget_peer` returns a value most callers ignore; the `bool` is the
  reason it is not a forward.
- Bad: four residuals keep the recurrence item red; four more non-fake
  findings and nine fakes remain after the slice.
- Bad: the new `_sync` proof adds one `name.hard-to-describe`.

### Confirmation

`make check` and `make gates` are green; `make dev && make tools-export-check`
has no diff; full `speckit verify` is 0 failed and 0 unbound;
`module.pass-through` falls 18 -> 13 with the four residuals recorded and the
nine fakes left; no suppression is added.

## Pros and Cons of the Options

- **A** — pros: measured, reviewable, no wire. Cons: a census task, a few
  signature changes.
- **B** — pros: one branch. Cons: mixed review, harder bisect.
- **C** — pros: no churn. Cons: recurrence stays.
- **D** — pros: shortest body. Cons: per-site judgement and public surface.

## More Information

Related: ADR 0015, ADR 0018, P-02, P-04, D-12. Program entry F-03b in
`doc/arch/quality/code-quality-roadmap.md`. The fake half is the follow-up
feature.

## Open Decisions

One owner decision remains at the end of phase R: whether the four accepted
residuals justify leaving `module.pass-through` recurrent instead of inlining
contracts. The census settled which functions are real.
