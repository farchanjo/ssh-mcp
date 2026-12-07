---
paths:
  - "src/**"
  - "tests/**"
  - "Cargo.toml"
  - "clippy.toml"
---
# Code quality

- **P-02 Lock-free hot paths (block).** Every shared producer and consumer
  path on the hot path is lock-free: `DashMap`, `ArcSwap`, `OnceCell`,
  `Atomic*`, `tokio::sync::broadcast`, `tokio::sync::Notify`, and `mpsc` for
  owned-resource serialization. No hot-path state type (`RunningCommand`,
  `RunningShell`, `RunningTransfer`, `SessionRef`, `ForwardHandle`,
  `ResourceLifecycle`, `SessionLifecycle`, `MultiplexLane`, `ChannelMux`, rsync
  transport state) carries a `Mutex` or `RwLock`. A change touching hot-path
  atomics or `ArcSwap` ships a loom invariant in `tests/lockfree_invariants*.rs`,
  gated `#[cfg(loom)]`.
- **P-03 Panic-free production code (block).** Production code never calls
  `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`, `dbg!`, `print!` or
  `eprintln!`; an absence is propagated as `Result`/`Option` or typed as a
  domain error. A match on a closed enum stays exhaustive (no `_ =>`). Every
  `#[allow(...)]` carries `reason = "..."`. A lint is never silenced, and a
  test is never ignored, to make the gate green.
- **D-08 Fail loud (block).** Same rule from the doctrine catalogue: return a
  `Result`/`Option`, add a typed error, or handle the absence explicitly.
- **D-05 Object Calisthenics (block).** Entities stay small, names stay
  meaningful, nesting stays shallow, primitives and collections are wrapped.
- **D-07 Enforced lints and exact pinning (block).** The lint configuration
  stays at the strongest level; dependencies, CI actions and container images
  are pinned exactly. **D-17 (advisory):** the lockfile is committed.

## Concrete limits

- Functions under 30 lines, cognitive complexity under 25, at most 7 arguments
  (`clippy.toml`).
- `Arc::clone(&x)`, never `x.clone()` on an `Arc`.
- Test policy: a test module may call `unwrap`/`expect` under an
  `#[allow(..., reason = "...")]`; production code may not. The `reason`
  strings in `src/` point back to this policy.
- A new dependency is a design decision: standard library first, then the
  pinned stack (`tokio`, `russh`, `rmcp`, `axum`); never `async-trait`.
