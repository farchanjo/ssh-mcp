# Implementation Plan: Session Reuse Safety

## Overview

Three defects, three commits, one surface: the session-reuse path. A new
`ConnectFlightPort` single-flights `reuse=auto` per identity so concurrent
callers converge on one handshake; `ssh_run` learns the connect origin and
disconnects only a session it created; `execute_ssh_command` bounds the whole
health probe with one deadline instead of bounding only the output collection.

The work is confined to `src/domain/identity.rs`, `src/ports/`,
`src/adapters/connect_flight/`, `src/adapters/ssh/`, `src/application/`,
`src/infra/mcp/`, `src/composition/`, `tests/` and the corpus. No wire
artifact changes. `doc/arch/adr/0010-session-reuse-safety.md` records the
cross-layer single-flight decision (P-08) before the code.

The three commits are independent and land in the order FR-A, FR-B, FR-C.
FR-B does not depend on FR-A for correctness, but both touch
`connect_session`; landing FR-A first keeps the rebase trivial.

`research.md` is not created: the line evidence lives in `spec.md` and the
ADR. Every fact below was read from the feature worktree at the commit
`speckit specify` branched from.

## Technical Approach

### 1. Single-flight Auto connects (FR-001 to FR-005, NFR-001, NFR-003, NFR-004)

New value object `ConnectIdentity { address: Address, username: String }` in
`src/domain/identity.rs`, with `new`, `address()`, `username()`, `Hash`, `Eq`
and a unit test that two identities with the same pair are equal. The pair is
the one `SessionEntity::matches_identity` uses (`src/domain/session.rs:51-53`);
`agent_id` stays out of the key because `Auto` already reuses across agents
and only ranks (`connect_session.rs:394-403`).

New async port `src/ports/connect_flight.rs`:

```rust
pub enum FlightBegin {
    Leader(FlightLeader),
    Follower(Result<SessionEntity, DomainError>),
}

#[trait_variant::make(ConnectFlightPort: Send)]
pub trait LocalConnectFlightPort: Sync {
    async fn begin(&self, identity: ConnectIdentity) -> FlightBegin;
}
```

`FlightLeader` is a guard: `succeed(&self, session: &SessionEntity)`,
`fail(&self, error: &DomainError)`, and a `Drop` that publishes
`DomainError::ConnectFailed("connect cancelled")` when neither ran. The guard
owns the `Arc<FlightSlot>` and the key, so a cancelled leader cannot pin the
identity.

The adapter `src/adapters/connect_flight/mod.rs` owns
`DashMap<ConnectIdentity, Arc<FlightSlot>>`; a slot holds
`Notify` + `OnceCell<Result<SessionEntity, DomainError>>`. `begin` is the
`entry` API: an occupied entry waits on `notified()` (created before the
`OnceCell` check to avoid a lost wakeup), then reads the cell; a vacant entry
inserts a slot and returns `Leader`. `succeed`/`fail` set the cell (ignore
`set` when already set), `notify_waiters()`, then remove the key. Everything
is sync except `begin`; no `Mutex`, no `RwLock`, no `dashmap` import in
`src/application/`.

`ConnectSessionUseCase` gains a required generic parameter
`F: ConnectFlightPort + Send + Sync` and a `flight: Arc<F>` field; `new` gains
it as a sixth argument. The format is the one every other port already uses,
so a forgotten composition wiring is a compile error (P-01, D-08).
`UseCases` gains the same parameter and its `connect` field names it. A
default type parameter is not used: the composition root is the only place
that may choose the adapter, and a default would let a fixture silently fall
back to a second implementation.

`execute` keeps its current shape until the explicit-id attempt (`:195-205`);
then, for `ReusePolicy::Auto`, it delegates to `execute_auto_flight`.
`ForceNew` and `Suggest` keep `probe_for_policy` + `decide_reuse` +
`create_new_connection` verbatim.

The generic ripple, found with `findReferences` and listed so the task is
mechanical: `src/composition/mod.rs:96` (declaration) and `:118` (field),
`src/composition/prod.rs:174` (`ProdUseCases` alias) and `:370`
(construction), `src/application/connect_session.rs:459` (test alias) and
`:479` (test construction), and `src/infra/mcp/tool_router.rs:1519`, `:1549`,
`:2765`, `:2839`, `:4162`, `:3256`, `:3462`, `:3483`. The test module builds
the real `ConnectFlightAdapter`; no no-op adapter is added.

`execute_auto_flight`:

1. `begin(identity)`.
2. `Leader`: run `probe_for_policy`; on a `decide_reuse` hit publish that
   entity and return the hit. Otherwise run `create_new_connection`; on
   success publish the entity, on error publish the error, then return.
3. `Follower(Ok(session))`: return `Reused { session, persistent:
   req.persistent, inactivity_timeout }` without probing or inserting.
4. `Follower(Err(error))`: return the error.

A follower observes one outcome; it never retries. `persistent` comes from the
follower's request, as a reuse does today (`:418-428`).

The production composition (`src/composition/prod.rs:174` and `:370-376`)
pins `ConnectFlightAdapter` in the `ProdUseCases` alias and builds it once for
the `new` call, in every binary that builds the use-case container.

Loom: `tests/lockfree_invariants.rs` gains a `#[cfg(loom)]` model of the slot
(`loom::sync::Mutex<Option<Result<..>>>` + `loom::sync::atomic::AtomicBool`
wakeup flag + `loom::sync::Arc`) with one leader and two followers; the
invariants are exactly one leader and every follower observes an outcome. The
production types cannot run under loom (`DashMap` and `tokio` are not
loom-aware, `CI.md:77`), so the model mirrors the state machine.

### 2. `ssh_run` disconnects only what it created (FR-006, FR-007)

`session_id_from_connect` returns `(SessionId, ConnectOrigin)` with
`enum ConnectOrigin { Created, Reused }`; `Connected` maps to `Created` and
`Reused` to `Reused`. `Suggested` keeps the `Internal` error arm.

`run_disconnect_after` gains `created: bool` and returns `false` before
touching the use case when `!disconnect_after || !created`. The
`disconnect_after` argument alone no longer decides. On a created session the
behavior is unchanged, including tolerating a disconnect failure and rendering
`true` (the session is already purged from the repository by
`DisconnectSessionUseCase`; `disconnect_session.rs:227-240`). A reused session
is left open, its shells, commands, transfers, forwards and health lane
untouched, and the existing `NEXT:` line appears because `disconnected` is
`false` (`render/execute.rs:505-507`).

The rendered line, the structured key and the types do not move
(`render/execute.rs:499-501`, `:552`). Only the value follows the origin.

Planned proofs: a unit test in `src/infra/mcp/tool_router.rs::tests` seeds a
healthy session through `FakeSshClient` and `DashMapSessionRepo` and asserts
the session survives and no `Disconnect` call is recorded; a second test
asserts a fresh identity is connected then disconnected. A render test pins
the `false` value on both channels.

Python: `scripts/test_v47_ssh_run.py` gains one case that runs
`ssh_run(disconnect_after=false)`, then `ssh_run` with the default against the
same process and identity, and asserts the second response carries
`disconnected: false` and the session is still listed. Each pytest test gets a
fresh server process (`scripts/helpers/fixtures.py:176-186`), so the existing
`test_ssh_run_happy_path_disconnects_by_default` keeps its created-session
assumption.

### 3. Bound the health probe end to end (FR-008 to FR-010, NFR-002)

`execute_ssh_command` (`src/adapters/ssh/internal/client.rs:450-492`) computes
`let deadline = time::Instant::now() + timeout;` once. The channel open and
exec run under `time::timeout_at(deadline, open_and_exec_command(..))`; a
timeout there returns `SshCommandResponse { timed_out: true, exit_code: -1,
stdout/stderr empty }` with no channel to close. On success the collection
runs under `time::timeout_at(deadline, collect_sync_output(..))`; a timeout
keeps the partial buffers, logs the existing warning, then closes the channel.
The two `time::timeout` calls of the current implementation collapse into
this one deadline.

`health_check` (`russh_adapter.rs:825-843`) is unchanged: it already maps
`timed_out` to `DomainError::Timeout`, and both probe loops already treat any
`Err` as unhealthy and purge (`connect_session.rs:280-292`,
`list_sessions.rs:181-193`). Probes stay serial; no task is spawned.

The bound also covers the synchronous `execute` path (`russh_adapter.rs:731`),
which passes its own command timeout. That is the same defect one call site
over and needs no separate change.

Proofs: `client.rs::tests::deadline_covers_channel_open_and_exec` holds the
open phase on a pending future under tokio paused time and `advance`s past the
deadline, so the test asserts the bound without wall-clock waiting;
`...::bounded_open_returns_the_channel_inside_the_deadline` covers the
in-deadline path with the same virtual clock. Dev-only `tokio/test-util` is
added for `pause`/`advance`. The integration proof for a truly silent peer is
the Python suite, which owns a real sshd; the cargo proof stays at the
deadline and the error mapping.

### 4. Documents (FR-011, FR-012)

- `docs/API.md:419-440`: state that `DISCONNECTED` is `true` only when the
  call created and disconnected the session; a reused session stays open.
- `docs/MIGRATION.md`: one paragraph that an `ssh_run` call which reuses a
  session no longer tears it down, so `disconnect_after=true` means "disconnect
  if this call created it".
- `src/infra/mcp/tool_router.rs:2295`: the `ssh_run` description `Workflow`
  step 3 and the `Cost:` line state the same rule.
- `CHANGELOG.md`: one `Fixed` entry per defect, no version bump.

Owners: docs-lead for `docs/API.md`, `docs/MIGRATION.md` and `CHANGELOG.md`;
implement-lead for the description in `src/`.

## Decisions

### D-1 Generic port and adapter, not a use-case map

Option C of ADR 0010. The use case is generic over `F: ConnectFlightPort` and
`new` takes a sixth argument; `UseCases` carries the parameter. Static
dispatch, compile-time wiring, no `dyn` port and no `dashmap` import in
`application`. The cost is the mechanical ripple listed in §1.

### D-2 Key is address and username

The `matches_identity` pair. `agent_id` ranks, it does not key. Two agents on
one host/user share a flight, matching today's cross-agent `Auto` reuse.

### D-3 Followers get the leader's error, no retry

One handshake per flight. A client that wants an independent attempt retries.
The guard drop publishes a cancellation error, so a dropped leader cannot hang
a follower.

### D-4 Only `Auto` joins

`ForceNew` and `Suggest` bypass the flight. Their existing tests stay green
and are the proof.

### D-5 Origin decides the disconnect

`Connected` disconnects when `disconnect_after` is true; `Reused` never does.
The value, not the shape, follows the origin.

### D-6 One deadline for the probe

`time::timeout_at` around the open+exec and around the collection. A
pre-channel timeout returns empty buffers; a collection timeout keeps partial
output and closes the channel. No new configuration key; `health_probe_timeout`
already exists.

### D-7 Probes stay serial

`partition_by_health` and `probe_identity_matches` keep their loops and their
order. Concurrency is a separate change.

### D-8 Documents

Only the four files of §4. The tool catalogue files do not move.

## File Map

| File | Requirement |
| --- | --- |
| `src/domain/identity.rs` | FR-001 (the identity value object) |
| `src/ports/connect_flight.rs` (new) | FR-001 to FR-005 |
| `src/ports/mod.rs` | module registration |
| `src/adapters/connect_flight/mod.rs` (new) | FR-001 to FR-005 |
| `src/adapters/mod.rs` | module registration |
| `src/application/connect_session.rs` | FR-001 to FR-005 (flight, tests) |
| `src/composition/mod.rs` | FR-005 (`UseCases` parameter and field) |
| `src/composition/prod.rs` | FR-005 (alias and adapter pin) |
| `src/infra/mcp/tool_router.rs` | FR-005, FR-006, FR-007, FR-012 (generics, origin, tests, description) |
| `src/infra/mcp/render/execute.rs` | FR-007 (value tests only; no shape change) |
| `src/adapters/ssh/internal/client.rs` | FR-008 (deadline) |
| `src/adapters/ssh/russh_adapter.rs` | FR-008 (mapping test) |
| `tests/lockfree_invariants.rs` | FR-005 (loom model) |
| `tests/session_reuse_safety.rs` (new) | FR-011, FR-012 |
| `scripts/test_v47_ssh_run.py` | FR-006, FR-007 (live case) |
| `docs/API.md`, `docs/MIGRATION.md`, `CHANGELOG.md` | FR-012 |
| `doc/arch/adr/0010-session-reuse-safety.md` | FR-011 |
| `doc/arch/speckit.toml` | FR-011 (the implement-phase `[guard]` scope) |

## Verification Plan

Per commit, in the dev profile, `CARGO_BUILD_JOBS=4`:

1. `make check`
2. `make fmt`
3. `make lint-dev`
4. `cargo nextest run --lib <filter>` for the touched module
5. `make gates` before the commit
6. `speckit validate`

FR-A additionally runs `RUSTFLAGS="--cfg loom" cargo test --test
lockfree_invariants --release` only when the environment already has the loom
configuration; the dev-profile `make gates` skips `#[cfg(loom)]` by design.

No release build, no install, no signing (P-07). `cargo audit` is not run
again: no dependency moves.

`speckit verify` binds a `proved by` citation only to a sync `#[test]`
function. The async `#[tokio::test]` proofs stay `@planned` in the feature
file and keep their names in the `spec.md` acceptance; the sync proofs
(FR-005, FR-007, FR-008, FR-011, FR-012) carry the citation and pass.

## Constitution

- **P-01** — the new port is a pure trait, the use case is generic over it and
  the composition root pins the adapter; no adapter calls another adapter.
- **P-02** — the flight uses `DashMap`, `Notify` and `OnceCell`; no
  `Mutex`/`RwLock`; the loom model in §1 proves the handshake.
- **P-03** — no `unwrap`/`expect`/`panic!` in production; the adapter uses
  `entry`, `OnceCell::set` and `saturating_add`.
- **P-04** — the envelope, the `structured_content` twin, the tool names and
  the error taxonomy stay byte-identical; only the `DISCONNECTED` value
  follows reality.
- **P-05** — no new tool, argument or default; no addition is needed.
- **P-06** — `make gates` is the definition of done for each of the three
  commits.
- **P-08** — ADR 0010 is written before the code; the number is not reused.
- **P-09** — identifiers, comments, tests and documents are en-US.
- **D-01** — the spec and this plan precede the code.
- **D-03** — the import direction stays inward: `application` -> `ports` ->
  `domain`; the adapter only implements a port.
- **D-12** — three commits, one per defect, each with its tests.

## Rollback

Revert the commit. FR-A is one port, one adapter, one type parameter and its
construction sites; FR-B is one boolean threaded through two functions; FR-C
is one function body. No data migration, no configuration key, no wire
change.

## Open Decisions

None. Every mechanism above is settled; ADR 0010 carries the cross-layer
choice and its rejected alternatives.
