---
name: rust-lints
description: The ssh-mcp clippy and rustc lint baseline (forbid Layer A, deny pedantic/nursery/cargo, the named quality and lock-free denies) and the exact compliant pattern this codebase uses for each one. Use when writing Rust here, when clippy fails under make lint-dev, or before adding any allow or expect attribute.
---
# ssh-mcp lint baseline

Source of truth: `Cargo.toml` `[workspace.lints.clippy]` and
`[workspace.lints.rust]`, repeated as crate attributes in `src/lib.rs`, and
the thresholds in `clippy.toml`. The gate is `make lint-dev`
(`cargo clippy --all-features -- -D warnings`, dev profile); CI runs the same
set in release (`make lint`, never run it in a session). The gate does not
pass `--tests`, so test modules are not held to the production lints.

Never silence a lint to go green. Fix the code. When an exception is truly
needed, use `#[expect(lint, reason = "...")]` if the lint fires, or
`#[allow(lint, reason = "...")]` otherwise; a missing `reason` is itself a
deny (`allow_attributes_without_reason`).

## Layer A: forbid (cannot be overridden in production)

| Lint | Write instead |
|---|---|
| `unwrap_used`, `expect_used` | `?`, `ok_or(DomainError::...)`, `unwrap_or`, `map_or`, explicit `match` |
| `panic`, `todo`, `unimplemented` | return a typed `DomainError`; finish the code before the gate |
| `dbg_macro`, `print_stdout`, `print_stderr` | `tracing::{debug, info, warn, error}` |
| `exit` | return from `main` with an error; shutdown goes through the cancel token |
| `mem_forget` | let `Drop` run; hold the value in its owner |
| `infinite_loop` | every `loop` has a `break` or a cancel branch (`select!` on the token) |

Test modules may call `unwrap`/`expect`/`panic!` under a module-level
`#[allow(..., reason = "...")]` (see `src/domain/ids.rs` tests). That is the
only place.

## Layer B: deny groups

`clippy::all`, `pedantic`, `nursery`, `cargo` at `deny` (priority -1, so the
named lints below win). Allowed: `multiple_crate_versions` (transitive
duplicates from `russh`/`axum`). Crate-level allow for AFIT impls:
`unused_async_trait_impl` (`src/lib.rs`).

## Named denies and the compliant pattern

| Lint | Pattern in this codebase |
|---|---|
| `as_conversions` | `u32::try_from(x).unwrap_or(u32::MAX)` plus `saturating_*` arithmetic (`src/adapters/rsync/sftp/bwlimit.rs`). The only `as` casts sit in `const fn` helpers under `#[expect(clippy::as_conversions, reason = ...)]` (`src/adapters/rsync/wire/blocks.rs`). |
| `absolute_paths` | import the module, use two segments: `use std::fmt;` then `fmt::Display`. First-party imports are full `crate::...` paths (D-06). |
| `pub_use` | no re-exports; the three existing ones carry a reasoned allow (`src/domain/ringbuffer.rs`). |
| `wildcard_enum_match_arm` | list every variant of a closed enum; a partial lookup carries `#[expect]` with a reason. |
| `clone_on_ref_ptr` | `Arc::clone(&x)`, never `x.clone()` on an `Arc`. |
| `implicit_clone` | call `.clone()` explicitly, not `.to_owned()` on an owned value. |
| `map_err_ignore` | name the discarded error: `.map_err(\|_elapsed\| ...)`. |
| `if_then_some_else_none` | `cond.then(\|\| v)` or `cond.then_some(v)`. |
| `unseparated_literal_suffix` | `24_u32`, `0_u64`. |
| `tests_outside_test_module` | tests live in `#[cfg(test)] mod tests` or under `tests/`. |
| `format_push_string` | `write!(s, ...)` via `fmt::Write`, not `s.push_str(&format!(...))`. |
| `string_lit_as_bytes` | `b"literal"`. |
| `needless_raw_strings`, `needless_raw_string_hashes` | plain literal unless the raw form is required. |
| `missing_asserts_for_indexing` | prefer `.get()`; when indexing, assert the length first. |
| `ref_patterns` | match on `&value` instead of `ref` bindings. |
| `rest_pat_in_fully_bound_structs` | drop `..` when every field is bound. |
| `empty_structs_with_brackets` | `struct Marker;`, not `struct Marker {}`. |
| `redundant_type_annotations` | let inference work when the type is obvious. |
| `same_name_method` | an inherent method never shadows a trait method name. |
| `renamed_function_params` | trait impls keep the trait's parameter names. |
| `semicolon_inside_block` | `{ stmt; }` not `{ stmt };` style per the lint. |
| `large_include_file` | no big `include_bytes!`/`include_str!`. |
| `rc_mutex` | no `Rc<Mutex<_>>`. |

## Lock-free denies (P-02)

`await_holding_lock`, `await_holding_refcell_ref`,
`significant_drop_in_scrutinee`, `significant_drop_tightening`,
`mutex_atomic`, `mutex_integer`. Consequences: never `.await` with a
`DashMap` guard alive (snapshot into a `Vec`, drop the guard, then await);
use `Atomic*` instead of `Mutex<bool>`/`Mutex<u64>`. See the
`tokio-concurrency` skill.

## rustc denies

`unsafe_code` (deny, not forbid: a test may opt in with a reasoned allow for
env-var mutation), `unused_imports`, `unused_mut`, `unused_must_use`,
`unused_assignments`, `unreachable_code`, `unreachable_patterns`,
`unused_lifetimes`. `unexpected_cfgs` registers `cfg(loom)`.

## Thresholds (`clippy.toml`)

`too-many-lines-threshold = 30`, `cognitive-complexity-threshold = 25`,
`too-many-arguments-threshold = 7`, `type-complexity-threshold = 250`,
`msrv = "1.99"`. Split a function before it crosses 30 lines; group
arguments into a struct before the eighth.

## Other constraints

- No `clap`: its derive output fights the forbid baseline (`Cargo.toml` note).
- No `async-trait`: async ports use `trait-variant` AFIT (see `rust-idioms`).
- The MSRV pin and the lint tables move only by an accepted ADR.
