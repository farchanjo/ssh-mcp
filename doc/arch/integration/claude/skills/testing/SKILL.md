---
name: testing
description: How ssh-mcp is tested - nextest profiles, the test-fixtures feature and its fake adapters, unit-test layout, proptest, loom, chaos scenarios, exact-string smoke tests, the e2e-vm test and the Python MCP suites - with the file to copy for each. Use when writing or fixing any test.
---
# Testing ssh-mcp

Nextest is the only Rust runner. Dev profile only.

| Command | Runs |
|---|---|
| `make test` | `cargo nextest run --lib` (unit tests) |
| `make test-integration` | `cargo nextest run --tests --features test-fixtures` |
| `cargo nextest run --lib <filter>` | one unit test or module |
| `make check` | compile every target with `test-fixtures` |

`.config/nextest.toml`: default profile 4 threads, no retries, slow timeout
60 s terminated after 2 periods, leak timeout 250 ms. The `ci` profile adds
2 retries and fail-fast. Never raise retries or threads to hide a flaky test.

## Fixtures (`test-fixtures` feature)

Fakes are compiled with `#[cfg(any(test, feature = "test-fixtures"))] pub mod fake;`
(`src/adapters/clock/mod.rs`). Available: `FakeClock` (`AtomicU64`,
`advance`/`set`, `src/adapters/clock/fake.rs`), `SequentialIds`
(`src/adapters/id_generator/deterministic.rs`), `MapConfig`
(`src/adapters/config/memory.rs`), `FakeSshClient` (`src/adapters/ssh/fake.rs`),
`FakeSftpClient`, `FakeRsyncTransport`. Time in tests goes through the
`ClockPort` and `FakeClock`, never a real sleep when a fake can advance.

## Unit tests

- In `#[cfg(test)] mod tests` of the file under test, with
  `use super::{ExplicitNames}` and `crate::` fakes.
- A `type UseCaseUnderTest = ...` alias plus a `build_use_case()` helper
  (`src/application/connect_session.rs`).
- Names are behaviour sentences: `agent_disconnect_uses_the_same_cascade_and_spares_the_health_lane`.
- Async: `#[tokio::test(flavor = "multi_thread")]`.
- `unwrap`/`expect` allowed only under a module-level reasoned `#[allow]`.

## Integration layers under `tests/`

| Layer | Entry | Notes |
|---|---|---|
| Smoke / wire shape | `tests/v4_smoke.rs`, `v5_smoke.rs`, `v6_resume_smoke.rs`, `v7_rsync_smoke.rs` | exact-string assertions (no snapshot crate); a diff is a wire change |
| Protocol | `tests/v7_protocol_http.rs`, `tests/v7_protocol_negotiation.rs` | MCP version negotiation and HTTP transport |
| Property | `tests/property.rs` pulls `#[path = "property/x.rs"] mod x;` | `ProptestConfig::with_cases(64 or 256)`; regression seeds committed (`tests/property_rsync.proptest-regressions`) |
| Chaos | `tests/chaos.rs` links `tests/chaos/chaosNN_*.rs` | in-memory adapters only; `#[tokio::test(flavor = "multi_thread", worker_threads = 2)]` |
| Loom | `tests/lockfree_invariants*.rs` | `#![cfg(loom)]`, `loom::model(\|\| ...)` with `loom::sync`; full loom builds are blocked upstream (russh/axum vs tokio under loom), keep the invariants compiling in intent |
| Allocation | `tests/allocation_free_fast_path.rs` | fast path allocates nothing |
| VM e2e | `tests/v7_rsync_e2e_vm.rs`, `v7_rsync_wire_e2e_vm.rs` | `#![cfg(feature = "e2e-vm")]`, `--ignored`, needs `SSH_MCP_E2E_HOST`; owner-run |

## Python MCP suites (`scripts/test_*.py`)

- Run with the project `.venv` and `pytest.ini` (60 s timeout per test,
  `--strict-markers`, markers `requires_sshd`, `slow`).
- Binaries resolve from `target/$SSH_MCP_BUILD_PROFILE` (default `debug`),
  overridable with `SSH_MCP_BIN`, `SSH_MCP_STDIO_BIN`, `SSH_MCP_TAIL_BIN`
  (`scripts/helpers/paths.py`). Build first with `make dev`.
- `ssh_target` uses `SSH_MCP_TEST_TARGET` or starts a local paramiko sshd
  (`scripts/helpers/fixtures.py`); `scripts/conftest.py` re-exports fixtures.
- Update them when the MCP-visible surface changes.

## Which layer

Logic in one module: unit test. Use case against fakes: `tests/` with
fixtures. Wire shape: smoke suite. Input-space invariant: proptest. Failure
injection: chaos. Interleaving of atomics/`ArcSwap`: loom. Live server:
Python suite.

## Templates

| New test | Copy |
|---|---|
| Use case unit tests | `src/application/connect_session.rs` (tests module) |
| Chaos scenario | `tests/chaos/chaos07_clock_skew.rs`, register in `tests/chaos.rs` |
| Property | `tests/property/cursor.rs`, register in `tests/property.rs` |
| Loom invariant | `tests/lockfree_invariants_rsync.rs` |
| Python suite | `scripts/test_v47_ssh_run.py` with `scripts/helpers/fixtures.py` |
