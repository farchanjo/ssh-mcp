---
id: 01a252be-ea08-737c-b7cd-66563730549f
number: 010
slug: session-reuse-safety
status: implemented
created_at: 2026-12-07T23:02:53.192393645Z
---
# Feature Specification: Session Reuse Safety

Feature: 010-session-reuse-safety
Created: 2026-12-07

Three defects share one surface: the session-reuse path. Two concurrent
`ssh_connect(reuse=auto)` calls for the same identity both find no session,
both complete a full SSH handshake and both insert their own session
(`src/application/connect_session.rs:195-214`, `:219-230`, `:314-344`).
`ssh_run` reuses a session through `reuse=auto`
(`src/infra/mcp/tool_router.rs:3379-3400`) and then disconnects it
unconditionally (`:3482-3556`), destroying shells, commands, transfers and
forwards another workflow owns (`src/application/disconnect_session.rs:216-244`).
The health probe bounds only the output collection, not the channel open and
exec (`src/adapters/ssh/internal/client.rs:450-492`, `:497-509`), so a silent
peer stalls the probe for the keepalive budget (30 s x 3,
`src/adapters/ssh/internal/client.rs:116-122`) instead of the 10 s
`health_probe_timeout` (`src/adapters/ssh/russh_adapter.rs:125-145`).

## Why

- An orchestrator that fans out `ssh_connect(reuse=auto)` to one host builds
  N sessions, N keepalive loops and N credential exchanges where one
  connection would do. The duplicate sessions also multiply the
  `MaxSessions` pressure the channel-open retry exists to absorb.
- `ssh_run` is documented as a one-shot that reuses a session, but the reuse
  is only a lookup: the call tears the session down afterwards. A host that
  used `ssh_connect` and then one `ssh_run` loses its shells, running
  commands, transfers and forwards.
- `ssh_sessions` and `ssh_connect` probe health serially
  (`src/application/list_sessions.rs:175-195`,
  `src/application/connect_session.rs:272-297`). One silent peer stalls the
  whole list for up to three keepalives, although the configured probe
  timeout is 10 s.

## Decision provenance

The orchestrator split the measured problem into three defects under the
owner's instruction; the split and this boundary are registered for the
owner's review. The mechanisms are plan decisions: where the single-flight
state lives, the key it uses, and how a follower learns the leader's outcome.
ADR 0010 records the context, the drivers, the options and the constraints,
because the single-flight crosses `application`, `ports`, `adapters` and
`composition` (P-08).

## Behavior after the feature

1. Concurrent `ssh_connect(reuse=auto)` calls for the same identity
   (address, username) run one SSH handshake. The first caller is the leader;
   every caller that arrives while the leader is in flight is a follower.
2. A follower returns the leader's session as `Reused`, with its own request's
   `persistent` flag, exactly like a normal reuse. A follower whose leader
   fails returns the leader's error; it does not start a second handshake.
3. `reuse=force_new` never joins a flight. `reuse=suggest` keeps its
   probe-and-list semantics and never waits for another caller.
4. `ssh_run` disconnects only a session it created in that call. When the
   implicit connect returned `Reused`, the session stays open and the
   response carries `DISCONNECTED: false` (Markdown) and
   `"disconnected": false` (structured twin). The wire shape keeps every
   line, key and type; only the value reflects reality.
5. The whole health probe — channel open, exec request and output collection —
   is bounded by `health_probe_timeout`. On expiry the probe is a timeout, the
   session is unhealthy and the existing purge path runs.
6. Health probes stay serial in this feature; concurrency is not added to
   `ListSessionsUseCase` or `ConnectSessionUseCase`.

## Invariants

- **I-1** At most one SSH handshake per identity is in flight.
- **I-2** A completed flight leaves no entry behind: success, error and
  cancellation all release the identity slot.
- **I-3** Every follower observes exactly one outcome: the leader's session or
  the leader's error. No follower hangs.
- **I-4** `force_new` and `suggest` keep their pre-feature observable
  behavior.
- **I-5** The single-flight state is lock-free (P-02): no `Mutex`, no
  `RwLock`, and no `dashmap` import in `src/application/`.
- **I-6** `ssh_run` disconnects only a session whose `ConnectOutcome` was
  `Connected` in the same call.
- **I-7** The health probe never exceeds `health_probe_timeout` wall-clock
  time, including a stalled channel open and a stalled exec.
- **I-8** No tool, argument, response line, structured key, status value,
  resource URI or error code changes; `DISCONNECTED` keeps its name, line
  position and type.

## User Stories

- As an orchestrator, I want concurrent auto connects to one identity to
  share one connection, so that a fan-out does not multiply sessions and
  credential exchanges.
- As an operator, I want one session per identity under concurrency, so that
  the remote `MaxSessions` budget is not spent on duplicates.
- As a host, I want `ssh_run` to leave a reused session alone, so that a
  one-shot command does not destroy the shells, transfers and forwards of
  another workflow.
- As a host, I want `DISCONNECTED` to tell the truth, so that I can decide
  whether the session is still usable.
- As a host, I want a health probe to give up at the configured timeout, so
  that one silent peer does not stall `ssh_sessions` for the keepalive
  budget.

## Out of Scope

- **Idempotency replay of a disconnected session.** A retried call whose
  `_meta.idempotency_key` replays a cached `SESSION_ID` returns that id even
  when the session was disconnected after the cached call. That is the
  documented replay semantics within `SSH_IDEMPOTENCY_TTL_SECS`; the cache is
  not taught to re-open a session.
- **Concurrent health probes.** `partition_by_health` and
  `probe_identity_matches` stay serial; a bounded join-set is a separate
  change.
- **The `ssh_run` command-error path.** A created session whose command
  errors is still left open today (`tool_router.rs:3509-3522`); this feature
  does not change that. It is recorded as an accepted risk.
- **Credentials in the flight key.** The key is address and username, the
  same pair `SessionEntity::matches_identity` uses
  (`src/domain/session.rs:51-53`); a password or key difference does not
  create a second connection, matching today's `Auto` reuse.
- **MCP `2026-07-28`.** The protocol ceiling stays `2025-11-25`.
- **Release builds, install and signing (P-07).**

## Functional Requirements

### FR-001 Concurrent auto connects for one identity share one handshake

`ConnectSessionUseCase::execute` serializes `reuse=auto` per identity. The
first caller registers an in-flight identity slot and runs the existing probe,
reuse decision and connect. A caller that finds the slot occupied waits for the
leader's outcome instead of probing and connecting. The identity is
`(Address, username)`; `agent_id` is not part of the key because `Auto`
already reuses across agents and only ranks matches
(`connect_session.rs:394-403`).

**Acceptance.**
`crate::application::connect_session::tests::concurrent_auto_connects_share_one_handshake_sync`
runs two `execute` calls with `reuse=Auto` against one fake SSH client whose
`connect` waits on a barrier, and asserts the fake recorded exactly one
`Connect` call and that both outcomes name the same session id.
`...::auto_connect_during_a_flight_never_probes_sync` asserts the follower's
`health_check` count is zero.

### FR-002 A follower returns the leader's session as `Reused`

A follower builds `ConnectOutcome::Reused` from the leader's persisted entity.
It uses its own request's `persistent` and the configured inactivity timeout,
exactly like a normal reuse (`connect_session.rs:418-428`). The follower does
not mint an id and does not insert a row.

**Acceptance.**
`crate::application::connect_session::tests::follower_returns_reused_with_the_leader_session_sync`
asserts the follower outcome is `Reused` with the leader's id, the repository
holds one row, and the follower's `persistent` value is the one it requested.

### FR-003 A leader failure reaches every follower and releases the slot

When the leader's connect fails, every waiter returns that error. The slot is
released so the next caller probes normally. A leader cancelled mid-flight
also releases the slot.

**Acceptance.**
`crate::application::connect_session::tests::leader_failure_reaches_every_follower_sync`
queues one connect error, runs two concurrent calls and asserts both return
`ConnectFailed` and the repository is empty.
`...::a_later_connect_after_a_failed_flight_connects_normally_sync` runs a third
call and asserts one `Connect` call.
`crate::adapters::connect_flight::tests::a_dropped_leader_releases_the_slot`
drops the leader guard and asserts the next `begin` is a leader.

### FR-004 `force_new` and `suggest` keep their semantics

`force_new` skips the flight entirely; two concurrent `force_new` calls create
two sessions. `suggest` returns its `Suggested` list per call and never waits
on a flight. Both policies keep their existing tests green unchanged.

**Acceptance.**
`crate::application::connect_session::tests::force_new_concurrent_calls_create_two_sessions_sync`
and `...::suggest_concurrent_calls_do_not_join_a_flight_sync` assert the pre-feature
behavior. The existing `identity_match_with_suggest_yields_suggested_with_matches`
and `identity_match_with_force_new_skips_lookup_and_connects` stay green.

### FR-005 The in-flight state is a lock-free generic port with an adapter

A new async port `ConnectFlightPort` declares the leader/follower split under
the `trait-variant` AFIT surface. `ConnectSessionUseCase` gains a required
generic parameter `F: ConnectFlightPort` and `new` a sixth argument, so the
composition root pins the `DashMap` + `Notify` + `OnceCell` adapter and a
missing wiring is a compile error (P-01, D-08). `UseCases` gains the same
parameter. No `Mutex`/`RwLock` and no `dashmap` import in
`src/application/`. A loom model exercises the
leader-publishes/follower-waits state machine.

The two `ConnectSessionUseCase::new` construction sites are
`src/composition/prod.rs:370` and `src/application/connect_session.rs:479`
(test); the type positions that gain the parameter are
`src/composition/mod.rs:96` and `:118`, `src/composition/prod.rs:174` and
`src/infra/mcp/tool_router.rs:1519`, `:1549`, `:2765`, `:2839`, `:4162`,
`:3256`, `:3462` and `:3483`.

**Acceptance.**
`crate::adapters::connect_flight::tests::leader_publishes_session_to_a_waiting_follower`
and `...::leader_publishes_error_to_every_follower` assert both outcomes.
`tests/lockfree_invariants.rs::loom_connect_flight_single_leader` is
`#[cfg(loom)]`, explores the interleavings and asserts exactly one leader and
no lost wakeup.

### FR-006 `ssh_run` disconnects only a session it created

`session_id_from_connect` returns the origin next to the id. The disconnect
step runs only when `disconnect_after` is true and the origin is `Connected`.
A `Reused` outcome leaves the session, its shells, commands, transfers and
forwards untouched.

**Acceptance.**
`crate::infra::mcp::tool_router::tests::run_reused_session_stays_connected_sync`
seeds a healthy session for an identity, calls `ssh_run` with default
`disconnect_after`, and asserts the session still exists and the fake recorded
no `Disconnect`.
`...::run_created_session_disconnects_sync` asserts a fresh identity is connected
and then disconnected.

### FR-007 `DISCONNECTED` reflects the real outcome and the wire shape is fixed

The Markdown line and the structured key keep their names, order and types.
`DISCONNECTED: true` means the call ran the disconnect; `false` means it did
not. The `NEXT:` line appears exactly when the session stays alive
(`render/execute.rs:481-513`).

**Acceptance.**
`crate::infra::mcp::render::execute::tests::run_render_emits_disconnected_false_when_session_kept`
and `...::run_structured_mirrors_run_render` stay green.
`crate::infra::mcp::tool_router::tests::run_reused_session_renders_disconnected_false`
asserts the rendered body and the structured twin agree.

### FR-008 The health probe is bounded end to end

`execute_ssh_command` computes one deadline from its `timeout` argument and
bounds the channel open, the exec request and the output collection with it.
A timeout before the channel exists returns `timed_out: true` with empty
buffers and no channel to close; a timeout during collection keeps the partial
buffers and closes the channel. `health_check` maps `timed_out` to
`DomainError::Timeout`.

**Acceptance.**
`crate::adapters::ssh::internal::command::tests::deadline_covers_channel_open_and_exec`
drives a command whose open never resolves and asserts the call returns
`timed_out` inside the timeout plus slack.
`crate::adapters::ssh::russh_adapter::tests::health_check_timeout_maps_to_timeout`
asserts the adapter error variant.

### FR-009 A timed-out probe marks the session unhealthy and purges it

Both probe loops treat a timeout like any other probe error: the session is
disconnected and removed, and counted in `replaced` / `removed_dead`. The
existing purge tests stay green.

**Acceptance.**
`crate::application::connect_session::tests::probe_timeout_purges_the_session_sync`
queues a `Timeout` probe and asserts the session is removed and `replaced` is
one. `crate::application::list_sessions::tests::probe_timeout_lands_in_removed_dead_sync`
asserts the list outcome.

### FR-010 Health probes stay serial

`partition_by_health` and `probe_identity_matches` keep their sequential loop
and their newest-first ordering. No task is spawned per probe.

**Acceptance.**
`crate::application::list_sessions::tests::all_healthy_sessions_are_returned_newest_first_sync`
and `...::mixed_healthy_and_dead_partitions_correctly_sync` stay green.

### FR-011 ADR 0010 records the decision before code

`doc/arch/adr/0010-session-reuse-safety.md` is a MADR 4.0 record with
complete front matter (`status: proposed` until the owner settles it), a
non-empty `deciders` list, the two real alternatives (use-case-local map,
single-flight inside the SSH adapter) with the rejected ones explained, and
both consequence directions. The number 0010 is the one `speckit specify`
minted; numbers 0010 to 0012 already name product ADRs under `docs/adr/`, so
the record names its own path when it means this ADR.

**Acceptance.**
`speckit validate` reports no `madr` finding for the file and every
cross-reference resolves.

### FR-012 The gate is green and no wire artifact moves

The P-06 gate passes in the dev profile. `docs/API.md`, `docs/MIGRATION.md`
and the `ssh_run` tool description state the new `DISCONNECTED` semantics.
No tool catalogue file, status value or error code changes.

**Acceptance.**
`cargo fmt --all -- --check`, `cargo check --all-features --all-targets`,
`cargo clippy --all-features -- -D warnings`, `cargo nextest run --lib` and
`cargo nextest run --tests --features test-fixtures` exit 0;
`make tools-export-check` exits 0; `speckit validate` exits 0 with zero
errors and zero warnings.

## Non-Functional Requirements

### NFR-001 Handshake count

Two concurrent `Auto` connects for one identity perform one SSH handshake, not
two. Three concurrent calls perform one.

### NFR-002 Probe bound

A health probe against a silent peer returns within
`health_probe_timeout + 250 ms`, measured from call entry.

### NFR-003 Flight state is bounded

At most one entry per identity exists; the entry is removed on success, error
and cancellation. A completed flight leaves the map empty.

### NFR-004 Lock freedom

No new `Mutex` or `RwLock`; the manifest lint set stays unchanged. The
single-flight adapter uses `DashMap`, `Notify` and `OnceCell`.

### NFR-005 Dev profile

No release build, install or signing (P-07).

## Edge Cases

- Leader succeeds after a follower registered: the follower gets `Reused`.
- Leader fails: every follower gets the error; a later call retries normally.
- Leader cancelled by its caller: the guard drop releases the slot, followers
  observe the leader's cancellation error.
- Follower and leader request different `persistent` flags: the follower
  renders its own flag on the `Reused` outcome.
- Follower and leader send different credentials for the same user: the
  follower reuses the leader's authenticated session, as `Auto` does today.
- Follower and leader differ in `agent_id`: the key ignores it; the follower
  reuses the leader's session and does not re-rank.
- A `force_new` call races an `Auto` flight: `force_new` ignores the slot and
  connects.
- Channel is open but exec stalls: the deadline fires, the channel closes and
  the probe reports a timeout.
- Channel open stalls: the deadline fires with no channel to close.
- A probe times out for a session with an agent: the purge unregisters the
  agent binding like any other purge.
- `ssh_run` reuses a session owned by another agent: it stays open and
  `DISCONNECTED` is `false`.
- `ssh_run` with `disconnect_after=false`: `DISCONNECTED` is `false` before
  and after this feature.

## Security Requirements

- **Data sensitivity/classification.** The flight key is the SSH address and
  username, neither secret. The flight stores a `SessionEntity` (no
  credentials: `SessionEntity` carries id, address, username, timestamps and
  flags). The health probe sends the fixed literal `echo 1`; no payload bytes
  change.
- **Authentication/authorization.** No new authenticated surface. A follower
  joins a connection already authenticated for the same username and address;
  credentials are not re-compared, which matches today's `Auto` reuse. Two
  different users on one host keep separate flights. The probe is an ordinary
  exec channel under the session's existing authorization.
- **Input validation.** The address is parsed by `parse_address` before the
  flight key is built, and the username is bounded by the tool argument
  schema. The key is derived, not parsed. One slot per identity exists and a
  guard drop removes it, so a cancelled leader cannot pin a key.
- **Cryptography in transit/at rest.** None is added. The handshake and its
  algorithms are untouched; the flight only shares an existing handle. The
  probe bound adds no key material.
- **Logging/audit.** No new hot-path log line. A failed or timed-out probe is
  already visible through the purge path and the `removed_dead` count; a
  follower is visible as a `REUSED` response. No credential appears in a log
  line or in an error detail.
- **Error-handling information exposure.** A follower renders the leader's
  `DomainError` through the existing `render_tool_error` mapping, so the code,
  category and retry semantics are unchanged and the detail carries no
  credential. The timeout detail names the session id only
  (`russh_adapter.rs:831-835`).

## Acceptance Scenarios

Given two concurrent `ssh_connect` calls with `reuse=auto` for one address
and username
When  both run
Then  one SSH handshake happens and both outcomes name one session
      (FR-001, NFR-001).

Given a follower that registered while a leader is in flight
When  the leader completes
Then  the follower returns `Reused` with the leader's session (FR-002).

Given a leader whose connect fails or is cancelled
When  the flight unwinds
Then  every follower returns the leader's error and the slot is free
      (FR-003, NFR-003).

Given concurrent calls with `reuse=force_new` or `reuse=suggest`
When  they run
Then  neither joins a flight and both keep their pre-feature behavior
      (FR-004).

Given the in-flight state under the loom model
When  the interleavings run
Then  exactly one leader exists and no follower misses its wakeup
      (FR-005, NFR-004).

Given a healthy session for the target identity
When  `ssh_run` runs with the default `disconnect_after`
Then  the session stays open and `DISCONNECTED` is `false` (FR-006, FR-007).

Given no session for the target identity
When  `ssh_run` runs
Then  the session is created and then disconnected and `DISCONNECTED` is
      `true` (FR-006, FR-007).

Given a silent peer whose channel open or exec never returns
When  the health probe runs
Then  it returns within the timeout plus slack and counts as unhealthy
      (FR-008, FR-009, NFR-002).

Given a session list with several candidates
When  the health probes run
Then  they run serially and the newest-first order is preserved (FR-010).

Given the finished tree
When  the gate and `speckit validate` run
Then  both are green and no wire artifact changed (FR-011, FR-012).

## Accepted Risks

- **AR-1 A follower joins a connection it did not authenticate.** The key is
  address and username, not credentials; a caller that supplies a wrong
  password still receives the leader's session. This is exactly what `Auto`
  reuse does today, but the window is now concurrent rather than
  probe-then-connect.
- **AR-2 A follower inherits the leader's request metadata.** `name`,
  `compress` and `agent_id` of the follower do not rewrite the stored entity;
  only `persistent` is rendered from the follower's request. This matches
  reuse.
- **AR-3 A failed leader fails every follower.** Followers do not start a
  second handshake; a client that wants an independent attempt retries.
- **AR-4 A created session whose command errors is still left open.**
  `ssh_run` returns before the disconnect step at `tool_router.rs:3509-3522`;
  the leak is pre-existing and unchanged.
- **AR-5 The probe bound covers one probe.** A list with N silent peers still
  costs N timeouts serially; concurrency is out of scope.
- **AR-6 Cancellation releases the slot by drop.** A leader future dropped
  without running its error branch still releases the slot; followers then
  observe `ConnectFailed` from the cancelled leader, not a hang.
- **AR-7 The idempotency cache replays a stale `SESSION_ID`.** Excluded by
  scope; the replay returns the cached id even if the session was
  disconnected.

## Observability

No metric or span is added. The effects are visible as one `ssh_connect:
CONNECTED` followed by `REUSED` responses under a concurrent fan-out, an
`ssh_run` response with `DISCONNECTED: false` when the session survives, and
a probe that stops at the configured timeout instead of three keepalives.
Conventions stay those of `doc/arch/observability/observability.md`; the
document is updated only if a metric table row names the probe cadence.

## Crew

- agent: spec-lead
  skills: ssh-mcp-dev, system-internals, protocols
- agent: implement-lead
  skills: ssh-mcp-dev, rust-lints, rust-idioms, tokio-concurrency, testing, ssh-transport, mcp-server, system-internals
- agent: ops-lead
  skills: ssh-mcp-dev, testing, rust-lints
- agent: docs-lead
  skills: ssh-mcp-dev, system-internals, mcp-server

## Clarifications

Answered on 2026-12-07 from the feature worktree and the source lines cited
below. Q-1 to Q-3 are plan decisions; Q-4 is settled here.

### Q-1 Is `agent_id` part of the flight key?

No. `Auto` reuse already crosses agents: `rank_by_agent_affinity` only orders
the healthy matches and falls back to the newest when none is owned by the
requester (`connect_session.rs:394-403`, `:885-911`). Keying on the agent
would create a second handshake for a host/user another agent is already
connecting to, which is the defect. The key is `(address, username)`, the pair
`matches_identity` compares (`src/domain/session.rs:51-53`).

### Q-2 What does a follower do when the leader fails?

Returns the leader's error. No second handshake. The leader guard removes the
slot on drop, so a cancelled leader releases the identity and every waiter
wakes with `ConnectFailed("connect cancelled")` instead of hanging. A client
that wants an independent attempt retries; the retry then becomes a leader.

### Q-3 Does `ssh_run` disconnect a created session whose command failed?

No, not in this feature. `run_one_shot` returns at the error arm
(`tool_router.rs:3509-3522`) before the disconnect step, so a created session
whose command errors is left open today. The origin change does not move that
arm. It is recorded as AR-4; only the `Reused` case is repaired here.

### Q-4 Where does the probe bound live?

In `execute_ssh_command` (`client.rs:450-492`), over one deadline, not in
`health_check`. Bounding at the adapter call site would drop the future
mid-collection and leak an open channel on a slow-but-alive peer; bounding
inside the function lets the collection timeout keep the partial output and
close the channel. The synchronous `execute` path (`russh_adapter.rs:731`)
gets the same bound for free, which is the same defect one call site over.
