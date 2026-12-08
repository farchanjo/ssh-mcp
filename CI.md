# Continuous Integration (CI)

## ssh-mcp Testing

Local + GitHub Actions gates run the same canonical command set. The gates that every PR must pass before review are listed below — each one is the exact command CI executes.

### Pre-commit gates (must pass)

| Gate | Command | What it verifies |
| --- | --- | --- |
| Build | `cargo build --release --all-features` | All three binaries (`ssh-mcp`, `ssh-mcp-stdio`, `ssh-mcp-tail`) compile clean with `port_forward` enabled |
| Format | `cargo fmt --all -- --check` | Source tree matches `rustfmt` (Rust 2024 edition style) |
| Lint | `cargo clippy --release --all-features -- -D warnings` | Strict baseline: forbid (`unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `dbg_macro`, `exit`, `mem_forget`, `infinite_loop`, `print_*`) + deny (`pedantic`, `nursery`, `cargo`, lock-free invariants `await_holding_lock`, `mutex_atomic`, `mutex_integer`, `significant_drop_*`). The `--all-targets` variant is **informational only** (`continue-on-error`): `forbid(unwrap_used/expect_used)` is incompatible with `#[tokio::test]` expansion and fails with E0453 in test targets. |
| Lib tests | `cargo nextest run --lib` | 2103 unit tests against use cases, ports, adapters, domain entities |
| Integration tests | `cargo nextest run --tests --features test-fixtures` | 167 integration tests across 12 binaries (see matrix below) |

nextest is the only test runner — locally and in CI. `Cargo.toml` schedules
(`--test-threads`, retries, timeouts) live in `.config/nextest.toml`; the job
count is pinned to 4 everywhere (`CARGO_BUILD_JOBS`, `[build] jobs`,
`test-threads`), so CI wall-clock tracks the local loop.

### PR Testing Workflows

The following gates run on every pull request:

| Job | Description | Toolchain | Features |
| --- | --- | --- | --- |
| Build | Compiles all three binaries on Linux + macOS | rust 1.99+ | `default,port_forward` |
| Build (no-default) | Compiles without `port_forward` (38 tools, smaller binary) | rust 1.99+ | `--no-default-features` |
| Fmt | `cargo fmt --all -- --check` | rust 1.99+ | n/a |
| Clippy | Strict lint gate (`--all-features`; `--all-targets` informational) | rust 1.99+ | `--all-features` |
| Lib tests | 2103 unit tests, nextest `ci` profile | rust 1.99+ | default |
| Integration tests | 167 integration tests across 12 binaries | rust 1.99+ | `test-fixtures` |
| Property tests | proptest suites (`property` 32 + `property_rsync` 9) | rust 1.99+ | `test-fixtures` |
| Chaos tests | Adversarial scheduler suites (`chaos` 41 + `chaos_rsync` 16) | rust 1.99+ | `test-fixtures` |
| Loom invariants | Lock-free model checking (`tests/lockfree_invariants*.rs`, gated `#[cfg(loom)]`) | rust 1.99+ + `RUSTFLAGS="--cfg loom"` | `test-fixtures` |
| Python integration | `pytest scripts/test_*.py` against running daemon / HTTP / VM | python 3.13 | n/a |

### Integration test matrix

The 167 integration tests are split across 12 binaries — each one targets a specific subsystem and runs against deterministic fixtures (no real SSH server needed for default suites; `e2e-vm` is gated and opt-in).

| Binary | Tests | Covers |
| --- | ---: | --- |
| `tests/v4_smoke.rs` | 2 | v4 wire-format smoke (legacy `ssh_*` channel) |
| `tests/v5_smoke.rs` | 12 | v5 lifecycle binding + channel mux + sub_id |
| `tests/v5_daemon_smoke.rs` | 7 | NDJSON daemon protocol end-to-end |
| `tests/v6_resume_smoke.rs` | 12 | SFTP resume + verify (ADR 0010) |
| `tests/v7_rsync_smoke.rs` | 9 | rsync hybrid transport (ADR 0011) |
| `tests/chaos.rs` | 41 | Adversarial scheduling — backpressure, lifecycle races, lane fairness |
| `tests/chaos_inline_push.rs` | 9 | Adversarial scheduling — inline-push ordering, seq allocation, oversize |
| `tests/chaos_rsync.rs` | 16 | rsync transport adversarial paths |
| `tests/property.rs` | 32 | proptest invariants on cursor monotonicity, lag policies, lifecycle CAS |
| `tests/property_inline_push.rs` | 11 | proptest invariants on inline-push fragment order and byte accounting |
| `tests/property_resume.rs` | 6 | proptest invariants on SFTP resume offset arithmetic |
| `tests/property_rsync.rs` | 10 | proptest invariants on rsync block-match path, hash kernels |

### End-to-end VM tests (gated)

The `e2e-vm` feature unlocks 8 wire-real tests that connect to a Linux VM running OpenSSH + `rsync 3.2.7`. Off by default; opt-in with `--features e2e-vm` and a reachable `vm.services` host.

| Binary | Tests | Covers |
| --- | ---: | --- |
| `tests/v7_rsync_e2e_vm.rs` | 2 | SFTP transport against live OpenSSH |
| `tests/v7_rsync_wire_e2e_vm.rs` | 6 | Wire transport — push and pull byte-identical against `rsync 3.2.7` |

### Loom invariants

Lock-free correctness is checked under the `loom` model checker. 32 invariants across three files, gated `#[cfg(loom)]` and run with `RUSTFLAGS="--cfg loom"`:

| File | Invariants | Covers |
| --- | ---: | --- |
| `tests/lockfree_invariants.rs` | 20 | Lifecycle CAS race, grace fire vs re-subscribe, cascade double-disconnect, cursor monotonicity, mux fairness, lane mpsc full + drop_oldest, concurrent lane add/remove during drain |
| `tests/lockfree_invariants_rsync.rs` | 7 | rsync block-match path under contention, hashtable rebuild, sliding-window cursor advance |
| `tests/lockfree_invariants_inline_push.rs` | 5 | inline-push seq reservation, per-lane queue ordering, cursor advance under split writes |

Full loom mode (model-checking the whole binary) is currently blocked by upstream `tokio` / `loom` incompatibility in `russh` + `axum` deps — invariants run in scoped harnesses instead.

### Python integration suites

`scripts/test_*.py` exercises the live MCP wire format end-to-end against a running ssh-mcp instance. The v7.0 `ssh_rsync` surface is covered by three transports — HTTP (`scripts/test_v7_rsync_http.py`), stdio (`scripts/test_v7_rsync_stdio.py`), and VM (`scripts/test_v7_rsync_vm.py`). 24 tests / 22 passed + 2 xfailed (the xfails cover the deferred local-FS adapter for `RsyncSftpFsPort`).

#### Windows subset

The PR gate runs these suites on Windows too, but only the platform-neutral subset. The `ssh_target` / `local_sshd` fixtures start an in-process paramiko sshd that spawns remote commands through a POSIX `/bin/sh` and imports the Unix-only `pty` module; Windows has neither, so `scripts/conftest.py` skips every item that depends on those fixtures (directly or through another fixture) and every item marked `posix_shell` — the tests that build `LocalSshdFixture` by hand instead of taking a fixture — while `SSH_MCP_TEST_TARGET` is unset. Of the 119 collected by the CI command, 25 run and 94 skip with a stated reason. Linux and macOS are unchanged and run all 119.

To run the sshd-backed tests on Windows, point the suite at a reachable SSH server: install `paramiko`, then run the same command with `SSH_MCP_TEST_TARGET=<user>@<host>:<port>` exported. The fixture then uses the real endpoint and the Windows skips disappear.

### Stress scripts

Optional load profiles — not part of the PR gate, used for performance regression hunts:

- `scripts/stress_concurrent_sessions.py`
- `scripts/stress_lane_fanout.py`
- `scripts/stress_rsync_throughput.py`
- `scripts/stress_subscription_churn.py`
- `scripts/stress_transfer_resume.py`

## Reproducibility

The full PR gate can be reproduced locally in one command:

```bash
cargo build --release --all-features                          \
 && cargo fmt --all -- --check                                \
 && cargo clippy --release --all-features -- -D warnings      \
 && cargo nextest run --lib                                   \
 && cargo nextest run --tests --features test-fixtures
```

`make gates` is the same set without the release-profile halves — format, dev
clippy and both nextest suites — and is the path to use while iterating.

If any step fails, fix the code — never disable a lint to silence a warning, and never bypass a failing test with `#[ignore]` without an issue link.
