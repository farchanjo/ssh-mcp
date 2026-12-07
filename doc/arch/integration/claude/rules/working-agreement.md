# Working agreement

- **P-07 A session builds in the dev profile (advisory).** Run the dev loop and
  stop at `make gates`: `make dev`, `make check`, `make fmt`, `make lint-dev`,
  `make test`, `make test-integration`. Never run `make release`,
  `make release-min`, `make all`, `make install`, `make sign`, `make lint` or
  any `cargo build --release`; CI owns the release-profile clippy gate. A
  change that appears to need a release build stops there and says so.
- **P-06 The verified-change gate (block).** `make gates` is the definition of
  done: `cargo fmt --all -- --check`, dev clippy with `-D warnings`,
  `cargo nextest run --lib`, `cargo nextest run --tests --features test-fixtures`.
  Nextest is the only test runner; every cargo invocation is pinned to 4 jobs.
  A failing test is fixed, not ignored.
- **P-08 Commits and recorded decisions (block).** Commits land only when the
  owner asks; then the main session runs `git commit` with an Angular header
  `<type>(<scope>): <subject>` (at most 72 characters, imperative, no trailing
  period), one logical change with its tests, no AI attribution, after
  `speckit validate` is green and `speckit commit check --message` passes.
  Subagents never commit or push. The main session runs `git push` only when
  the owner asks, after the commits it pushes passed `speckit validate`;
  `git merge` stays with the owner (settings deny it). A decision spanning more than one layer or changing a
  port surface is a MADR 4.0 ADR before the code; an ADR number is never reused.
- **P-09 Persisted artifacts are en-US (advisory).** Identifiers, comments,
  log and error strings, commit messages, branch names, ADRs and documents.
- **D-09 Declared licence (block).** MIT, declared in `Cargo.toml` and
  committed in `LICENSE`; the two never drift.
- **Stay inside the project directory.** The `confine-to-project` hook denies
  file tools, directory changes and writes outside the repository root.

## Governance

A constitution change needs an accepted MADR ADR with `deciders` and an
`amendments` entry. The MSRV pin and the `Cargo.toml [lints.*]` tables move
only by accepted ADR. A change to authentication, authorization or transport
encryption needs a maintainer acknowledgement (`MAINTAINERS`).

## Roles

Load the `ssh-mcp-dev` skill for procedures plus the stack skills
(`rust-lints`, `rust-idioms`, `tokio-concurrency`, `testing`, `ssh-transport`,
`mcp-server`, `system-internals`, `protocols`) before writing or reviewing code.
Delegate by role, never to a generic agent: `implement-lead` writes code and
tests, `ops-lead` owns build, CI and runbooks, `security-lead` keeps the threat
model, `review-lead` reviews a diff read-only, `spec-lead` owns the speckit
lifecycle artifacts, `docs-lead` owns the docs and the harness source, and
`research-lead` investigates code and standards read-only. See `agents-only.md`.
