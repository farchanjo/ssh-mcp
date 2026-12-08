---
status: accepted
date: 2026-12-07
deciders: [Fabricio Archanjo]
consulted: []
informed: []
---

# Session Reuse Safety

## Context and Problem Statement

Related decisions: the russh advisory upgrade is ADR-0001's, the hexagonal
layering is ADR-0002's, the lifecycle binding is ADR-0003's, the channel mux
fairness is ADR-0004's, the pause gate is ADR-0005's, the backpressure
policies are ADR-0006's, the error taxonomy is ADR-0007's, the debouncer
consumer lifetime is ADR-0008's and the subscription stability feature is
ADR-0009's. This ADR adds no tool, argument, response key or error code; it
adds one port, one adapter and one origin value.

`ssh_connect(reuse=auto)` is probe-then-create with no single-flight between
the probe (`src/application/connect_session.rs:219-230`) and the connect
(`:314-344`): `create_new_connection` mints its own id (`:323`) and awaits the
whole handshake (`:324-332`), so two concurrent callers for one identity both
insert and both succeed. The same window makes `ssh_run` dangerous, because
its implicit connect uses `reuse=auto` (`src/infra/mcp/tool_router.rs:3379-3400`)
and the orchestration discards whether the outcome was `Connected` or
`Reused` (`:3406-3415`) before disconnecting unconditionally (`:3482-3556`).
Disconnect is not cheap: it aborts transfers, closes shells, cancels commands,
closes lanes and stops forwards (`src/application/disconnect_session.rs:216-244`).

The single-flight crosses four layers. `application` may import `domain`,
`ports` and `tokio` but not `dashmap`
(`.claude/rules/architecture.md`, layer table); the in-flight state needs a
map and a wakeup, so it belongs in an adapter behind a port, and P-01 requires
the use case to stay generic over that port. P-08 makes a cross-layer decision
an ADR before the code. Lock freedom is P-02: no hot-path state type carries a
`Mutex` or `RwLock`.

The same feature bounds the health probe end to end. Today
`health_probe_timeout` (10 s default, `src/adapters/ssh/russh_adapter.rs:125-145`)
wraps only `collect_sync_output` (`src/adapters/ssh/internal/client.rs:464-468`);
`open_and_exec_command` (`:497-509`) is unbounded, so a silent peer waits for
the keepalive budget (30 s x 3, `:116-122`). That decision is adapter-local and
is recorded here only so the feature has one decision record.

## Decision Drivers

- One handshake per identity under concurrency; followers must converge on the
  leader's session, not merely on the leader's host.
- P-01: the use case stays generic over its ports, the composition root pins
  the adapter, and no adapter calls another adapter.
- P-02: no `Mutex`/`RwLock`; the state must be `DashMap` + `Notify` (or
  equivalent lock-free primitives) and carry a loom invariant.
- D-08: production cannot silently run without single-flight; the collaborator
  is a required constructor argument, not an optional one.
- D-12: the change stays reviewable; the generic ripple is mechanical and
  every construction site is listed below.
- `force_new` and `suggest` must not change observable behavior.
- No wire artifact moves; the `ssh_run` response keeps every line and key.

## Considered Options

- **Option A — a use-case-local map behind `ArcSwap<BTreeMap<..>>`.** No new
  port, and `arc_swap` is not on the `application` forbidden list. Rejected:
  the map is rebuilt on every insert, the state lives in the use case instead
  of an adapter that P-01 already treats as the home of shared state, and the
  fixture constructor would still need the map injected, so the port cost is
  paid without the placement benefit.
- **Option B — single-flight inside `SshClientPort::connect`.** No new port.
  Rejected: the adapter mints no session id and does not persist, so a
  follower would still return its own id and insert its own row unless the
  adapter learned the repository. It also cannot honor `suggest`, which
  returns a list of matches without connecting.
- **Option C — a new `ConnectFlightPort` with a lock-free adapter, injected
  as a required generic `F: ConnectFlightPort` on `ConnectSessionUseCase`.**
  Chosen. The port declares `begin` (leader or follower-with-outcome) under
  the `trait-variant` AFIT surface; the adapter owns a
  `DashMap<ConnectIdentity, Arc<FlightSlot>>` where a slot holds a `Notify`
  and a `OnceCell` outcome. `ConnectSessionUseCase` gains the `F` parameter,
  `new` gains a sixth argument, and `UseCases` gains the parameter so the
  composition root can pin `ConnectFlightAdapter`.

## Decision Outcome

Chosen option: **Option C**, because it keeps the layer direction and static
dispatch, makes a missing wiring a compile error, and gives the follower the
leader's entity rather than a second connection.

- The key is `(Address, username)`, the pair `SessionEntity::matches_identity`
  already compares (`src/domain/session.rs:51-53`). `agent_id` is not part of
  the key: `Auto` already reuses across agents and only ranks matches
  (`connect_session.rs:394-403`).
- Only `Auto` joins a flight. `force_new` skips it; `suggest` keeps probing
  and returns `Suggested` without waiting.
- The leader publishes the persisted `SessionEntity` on success and the
  `DomainError` on failure; every registered follower wakes on the shared
  `Notify` and reads the `OnceCell`. A leader guard removes the slot on drop,
  so a cancelled leader releases the key and followers observe an error rather
  than a hang.
- A follower returns `ConnectOutcome::Reused` with its own `persistent` flag,
  exactly like a normal reuse.
- `ssh_run` gains the connect origin: `session_id_from_connect` returns it and
  the disconnect step runs only for `Connected`. `DISCONNECTED` keeps its
  line, key and type and reports the truth.
- `execute_ssh_command` computes one deadline and bounds the channel open, the
  exec request and the collection with it; a pre-channel timeout returns
  `timed_out` with empty buffers, a collection timeout keeps the partial
  buffers and closes the channel. `health_check` maps it to `Timeout`.

Construction sites, found with `findReferences` on `ConnectSessionUseCase::new`
and on the type: `src/composition/prod.rs:370` and
`src/application/connect_session.rs:479` (test). Type positions that gain the
parameter: `src/composition/mod.rs:96` (`UseCases` declaration) and `:118`
(the `connect` field), `src/composition/prod.rs:174` (`ProdUseCases` alias),
`src/infra/mcp/tool_router.rs:1519`, `:1549`, `:2765`, `:2839` and `:4162`
(`UseCases` instantiations), and the helper signatures at `:3256`, `:3462`
and `:3483`. The test module builds the real `ConnectFlightAdapter`; no no-op
adapter is added.

### Consequences


- Good: a concurrent `Auto` fan-out performs one handshake and the followers
  receive `Reused`; a `force_new` fan-out still creates N sessions.
- Good: `ssh_run` no longer destroys another workflow's shells, commands,
  transfers and forwards, and the response says so.
- Good: one probe against a silent peer ends at `health_probe_timeout`
  instead of three keepalives, and the purge path is unchanged.
- Good: no wire artifact moves; the change is additive at the type level
  (`ConnectOutcome` origin is internal, `DISCONNECTED` is already a boolean).
- Good: a missing flight adapter is a compile error, so production cannot run
  with the defect silently reintroduced (D-08).
- Bad: a follower joins a connection it did not authenticate; credentials are
  not compared, the same as today's `Auto` reuse (accepted risk AR-1).
- Bad: the generic ripple. `UseCases` gains a twentieth type parameter and
  `ConnectSessionUseCase::new` a sixth argument; the two construction sites,
  five `UseCases` instantiations and the alias above change, and the
  `clippy::type_complexity` surface grows. The compiler names every missed
  site.
- Bad: a failed leader fails every follower; a client that wants an
  independent attempt retries (accepted risk AR-3).
- Bad: the flight adapter is one more hot-path state type and needs a loom
  model (NFR-004). The model mirrors the state machine; the production type
  itself cannot run under loom because `DashMap` and `tokio` are not
  loom-aware (the upstream conflict recorded in `CI.md:77`).
- Bad: probes stay serial, so a list of N silent peers still costs N
  timeouts (accepted risk AR-5).

Reviewed: 2026-12-08

Review note: re-read against master; the single-flight port and the ssh_run origin rule are in the tree, no later ADR supersedes them.
