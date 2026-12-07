---
name: ssh-mcp-dev
description: Step-by-step procedures for changing the ssh-mcp Rust MCP server - the dev make loop, adding a tool, argument, push scheme, environment variable, error code or hot-path state, and choosing the right test layer. Use before writing, reviewing or testing any code under src/ or tests/.
---
# ssh-mcp development procedures

The constraints live in `.claude/rules/` (`architecture.md`, `code-quality.md`,
`mcp-wire-contract.md`, `working-agreement.md`); the full text is
`doc/arch/memory/constitution.md`. This skill is the procedure.

Related skills: `rust-lints`, `rust-idioms`, `tokio-concurrency`, `testing`,
`ssh-transport`, `mcp-server`, `system-internals`, `protocols`.

## 0. Before any change

1. `speckit status`, `speckit next`; work only inside the active feature and
   its `tasks.md` item.
2. Read the feature `spec.md` FR and the scenario that must prove it.
3. Find the layer the change belongs to (`docs/ARCHITECTURE.md`, "Module map").

## 1. Dev loop

| Step | Command |
|---|---|
| Build | `make dev` |
| Compile every target with fixtures | `make check` |
| Format check | `make fmt` |
| Clippy, dev profile, `-D warnings` | `make lint-dev` |
| Lib tests | `make test` (one test: `cargo nextest run --lib <filter>`) |
| Integration, chaos, smoke | `make test-integration` |
| Done | `make gates`, then `speckit validate` |
| Tool catalogue drift | `make dev && make tools-export-check` |

## 2. Add or change a use case

1. Domain types first (`src/domain/`), pure data.
2. Port trait in `src/ports/` (`#[trait_variant::make(Port: Send)]` for async).
3. `*UseCase<Ports...>` in `src/application/`, generic over the ports.
4. Adapter in `src/adapters/`, plus a deterministic fixture adapter behind
   `test-fixtures` so `make check` and the integration suite can drive it.
5. Pin the concrete adapter in `src/composition/`.
6. Unit tests in the `#[cfg(test)]` module of each touched file.

## 3. Add a tool or argument (wire addition)

1. Opt-in only: new tool, or new argument whose default keeps today's output.
2. Router and args in `src/infra/mcp/`; render through the existing envelope helpers.
3. Description carries the sections the code uses: `When to use:`, `Workflow:`,
   `Overlap guidance:`, `Status values:`, `Errors:`, `Cost:` (plus
   `Idempotency:` for mutating tools); add the upstream `NEXT:`/`HINT:`
   response lines in the render module. The full end-to-end list is in the
   `mcp-server` skill (`REVIEW_CHECKLIST.md` still names an older footer).
4. `docs/API.md`, then `make dev && make tools-export` (owner asked) or
   `make tools-export-check`.
5. A Python case in `scripts/test_*.py` when the MCP-visible surface changes.

## 4. Add an environment variable

1. Default that preserves current behaviour; floor and cap in
   `src/adapters/config/internal/mod.rs`.
2. Row in `docs/CONFIGURATION.md`.

## 5. Add an error code

1. Structured variant in `src/domain/error.rs`, mapped to one ADR 0007 category
   with retry semantics.
2. Row in the `docs/LLM_GUIDE.md` error handbook.

## 6. Add hot-path state

1. Only `DashMap`, `ArcSwap`, `OnceCell`, `Atomic*`, `broadcast`, `Notify`, `mpsc`.
2. Follow `docs/DEVELOPMENT.md` "When you must add a new lock-free state" and
   the acquisition order for residual `DashMap` shard locks.
3. Add a loom invariant in `tests/lockfree_invariants*.rs` (`#[cfg(loom)]`).
4. A new long-lived resource gets a `ResourceLifecycle` (CAS
   `Owned -> Observed -> Releasing -> Closed`) and joins the session refcount cascade.

## 7. Pick the test layer

| Need | Layer |
|---|---|
| Logic inside one module | unit test in the file's `#[cfg(test)]` module (preferred) |
| Use case against fixture adapters | `tests/*.rs` with `--features test-fixtures` |
| Wire shape | snapshot suites `tests/v4_smoke.rs` .. `tests/v7_rsync_smoke.rs` |
| Invariant over inputs | `tests/property*.rs` (proptest) |
| Failure injection | `tests/chaos*.rs` |
| Interleavings | loom, `tests/lockfree_invariants*.rs` |
| Live MCP over HTTP/stdio | `scripts/test_*.py` with the project `.venv` |

## 8. Hand-off

Report the FR and task id, the commands run and their result, and the proposed
Angular header. The owner commits.
