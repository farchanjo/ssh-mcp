---
id: 01a25778-a925-71e3-820d-b03a504407d1
number: 031
slug: make-ssh-sessions-cheap-under-many-sessions-with-opt-in
status: implemented
created_at: 2026-12-08T20:45:00Z
---
# Feature Specification: Make `ssh_sessions` Cheap Under Many Sessions

Feature: 031-make-ssh-sessions-cheap-under-many-sessions-with-opt-in
Created: 2026-12-08

`ssh_sessions` is O(N) in bytes and latency. Measured on v7.2.0 over
loopback: N=100 costs 35,736 B (~8.9k tokens) and 4.16 s; the default
`max_items` 500 extrapolates to ~179 KB and ~21 s. Each session is emitted
twice (text ~107 B, structured JSON ~243 B; JSON is 69% at N=100).
`src/application/list_sessions.rs` probes every session sequentially with
`echo 1` (10 s timeout, `src/adapters/russh_adapter.rs:161`) before sorting
and truncating, so `max_items` does not reduce work and a blackholed host adds
10 s. There is no count-only path; args are only `agent_id`, `max_items`
(`src/infra/mcp/args/connection.rs:85-96`), renderers
`src/infra/mcp/render/connection.rs:312-339`, `:680-699`, result type
`src/infra/mcp/ssh_sessions_result.rs`.

Two opt-in flags, additive only (P-05: default = today; D-11: add, never
rename; P-04: frozen keys/envelope): `summary` and `probe`. The exact reply
shape is ADR 0022, presented to the owner before code.

## Why

- An orchestrator with many sessions pays tokens and seconds for a list it
  does not read.
- A count is often all it needs.
- The probe is the latency; a caller that just connected knows the sessions
  are alive.
- Default callers must see no change.

## Behavior after the feature

1. `summary: bool` default `false`. When true the text block is
   `SSH_SESSIONS: OK`, `TOTAL: <n>`, `NEXT:` (no `COUNT` line) and the
   structured twin is `{tool, status, sessions: [], count: 0, total: <n>,
   summary: true}`. `count` keeps its meaning; `total` is the pre-cap count.
2. `probe: bool` default `true`. When false the health probe is skipped; the
   count may include dead sessions until the next probed list, `healthy` is
   `null` and each text line says `health: unknown`.
3. No per-agent breakdown in v1; `agent_id` filters, and a breakdown can come
   later as another opt-in.
4. The default call is byte-identical to today; snapshot suites green.
5. A summary reply is ~constant size (target < 500 B at N=100); a
   `probe=false` reply's latency is independent of N.
6. The catalogue, `docs/API.md`, `docs/MIGRATION.md` and a Python test are
   updated with the flags.
7. Rejected options are recorded in the ADR: dropping the JSON twin, lowering
   `max_items`, removing null keys, probe concurrency.

## Invariants

- **I-1** Default `ssh_sessions` bytes are unchanged; the four snapshot
  suites stay green.
- **I-2** Every existing key keeps its name, order and type; the new flags
  are additive and opt-in.
- **I-3** `summary` and `probe` are independent; `summary` with `probe=true`
  still probes unless `probe=false`.
- **I-4** No suppression except the schemars default helpers: their `Option<T>` return is required because schemars emits `#default.and_then(...)`; the two `#[expect(clippy::unnecessary_wraps)]` carry that reason, same as `default_pty`/`default_wait`/`default_compress`.

## User Stories

- As an orchestrator, I want a count without entries, so that a fan-out check
  is cheap.
- As a caller that just connected, I want to skip the probe, so that the list
  returns at once.

## Out of Scope

- Probe concurrency.
- A new tool.
- Changing `max_items` or the default.

## Functional Requirements

### FR-001 `summary` arg

Add `summary: bool` (default false). True returns counts and no entries in the
ADR-decided shape; false renders today.

**Acceptance.**
A summary reply at N=100 is under 500 B; the default snapshot is unchanged.

### FR-002 `probe` arg

Add `probe: bool` (default true). False skips the probe and reports health as
unknown in the ADR-decided form.

**Acceptance.**
Latency with `probe=false` does not grow with N; default probes as today.

### FR-003 Catalogue and docs

The tool catalogue is regenerated (`make tools-export`), `docs/API.md` and
`docs/MIGRATION.md` gain the flags, and a Python test covers them.

**Acceptance.**
`make tools-export-check` green; the Python test passes.

### FR-004 Gate

`make gates`; full `speckit verify`; validate twice; catalogue unchanged
apart from the additions.

**Acceptance.**
Every command green.

## Security Requirements

The program baseline applies (`doc/arch/quality/verification-baseline.md`);
the flags expose no new data and keep the existing keys.

## Acceptance Scenarios

Given a caller that omits both flags
When  `ssh_sessions` runs
Then  the reply is byte-identical to today (FR-001, FR-002).

Given a caller that passes `summary=true`
When  the call runs
Then  the reply carries counts only and stays under 500 B at N=100 (FR-001).

Given a caller that passes `probe=false`
When  the call runs
Then  no probe is sent and latency is independent of N (FR-002).

## Edge Cases

- `summary=true` with `max_items` still reports the total before the cap.
- `probe=false` leaves `healthy` unknown, not false.
- `summary=true, probe=false` is the cheapest call.
- An empty repository keeps `COUNT: 0`.

## Observability

No metric, span or log line changes.

## Clarifications

Answered on 2026-12-08.

### Q-1 Why flags and not a new tool?

P-05; a new tool would split discovery. The flags are additive and default
off/on to preserve today.
