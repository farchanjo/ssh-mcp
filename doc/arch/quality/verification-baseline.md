# Verification Baseline

Canonical home of the measurement method, the build rules, the gate floors and
the validate baseline that the feature artifacts share. A feature artifact
points here instead of restating them, so a fresh clone keeps one copy. Every
row is the historical record of the run it names, not a promise about the
current tree.

## Measurement Method

Every measurement behind features 003, 005, 006 and 007 was taken on
2026-11-22 in a `/var/tmp/ssh-mcp/` spike with `RUSTC_WRAPPER=sccache` and
`CARGO_BUILD_JOBS=4` exported, one cargo invocation at a time, no `-j`, no
`--release`, no `nice` and no `taskset`. `df -h /tmp /var/tmp` was read before
the first build and after the last.

| Feature | Spike | Cleanup |
| --- | --- | --- |
| 003 | `/var/tmp/ssh-mcp/` | none |
| 005 | `/var/tmp/ssh-mcp/pause-spike/` | none |
| 006 | `/var/tmp/ssh-mcp/lane-spike/` | `target` deleted after the last build |
| 007 | `/var/tmp/ssh-mcp/guard-spike/` | `target` deleted when the results were recorded |

## Build Rules

Every task that builds keeps `RUSTC_WRAPPER=sccache` and `CARGO_BUILD_JOBS=4`
exported; no `-j`, no `--release`, no `nice`/`taskset`; tests run with
`cargo nextest run --test-threads num-cpus`, never `cargo test`; no `#[allow]`
and no `#[expect]` is added; no test is ignored, removed or weakened.

## Gate Floors

The gate is the verified-change gate of P-06
(`doc/arch/memory/constitution.md:109-112`), run from `/root/dev/ssh-mcp`:

- `cargo fmt --all -- --check`
- `cargo check --all-features --all-targets`
- `cargo clippy --all-features -- -D warnings`
- `cargo build --bins`
- `cargo nextest run --test-threads num-cpus --lib` (at least the feature floor)
- `cargo nextest run --test-threads num-cpus --tests --features test-fixtures`
  (at least the feature floor)
- `cargo build --no-default-features --target-dir target/no-default-features`
- `/root/dev/ssh-mcp/.venv/bin/python -m pytest -rs scripts/test_http.py`
- `/root/dev/ssh-mcp/.venv/bin/python -m pytest -rs scripts/test_transfer_progress.py`
- `/root/dev/ssh-mcp/.venv/bin/python -m pytest -rs scripts/test_v7_rsync_http.py`
- `/root/dev/ssh-mcp/.venv/bin/python -m pytest -rs scripts/test_v47_subscriptions.py`
- `/root/dev/ssh-mcp/.venv/bin/python -m pytest -rs scripts/test_v47_idempotency.py`
- the two adapted-script commands of features 007 and later, at 63 and 1 passed
- `cargo audit`

A floor is the total the feature's own tests make reachable; a feature may
exceed a floor and may not remove a test.

| Feature | Lib floor | Integration floor | Extra |
| --- | --- | --- | --- |
| 002 | 2116 | 2283 | none |
| 003 | 2122 | 2295 | none |
| 005 | 2141 | 2315 | none |
| 006 | 2142 | 2316 | none |
| 007 | 2154 | 2329 | adapted scripts: 63 and 1 passed |
| 008 | 2174 | 2349 | none |

## Validate Baseline

`speckit validate` runs before a feature and records its error set. A feature
may neither add a finding nor waive a rule. The nine one-each rules of the
first row are `readme.mermaid.missing`, `readme.index.missing`,
`readme.image.missing`, `readme.arch-link.missing`,
`pin.cargo.lockfile-missing`, `llms-txt.file.missing`, `fqcn.glob-import`,
`crew.roster.dangling` and `ci.gitlab.missing`.

| Feature | Binary | Errors | Rule set |
| --- | --- | --- | --- |
| 002, 003, 004 | `v0.48.2` | 70 | `fqcn.relative-super` 46, `branch.else` 8, `pin.ci.unpinned-action` 5, `pin.docker.unpinned-image` 2, and one each of the nine rules above |
| 005, 006, 007 | `v0.49.0` (`cdb45907 2026-11-22T08:38:26Z`) | 68 | the 70-error set with `branch.else` at 6: the binary no longer reports the two `let ... else { return; }` sites, and the one `llm-context.regeneration.drift` error it added against `AGENTS.md` was closed by `speckit generate agents` before the baseline |
| 008 | `v0.49.0` | 63 | the 68-error set less five landing-hygiene findings (`pin.cargo.lockfile-missing` and the four `readme.*` rules), leaving `fqcn.relative-super` 46, `branch.else` 6, `pin.ci.unpinned-action` 5, `pin.docker.unpinned-image` 2, and one each of `llms-txt.file.missing`, `fqcn.glob-import`, `crew.roster.dangling` and `ci.gitlab.missing` |

Feature 001 predates the table and states its own baseline.

## Program Security Baseline

Every code-quality feature applies these, so its spec points here instead of
restating them:

- **Data sensitivity.** No new data class; the refactor moves the same values.
- **Auth and authorization.** No change; no credential or permission boundary
  moves.
- **Input validation.** The same inputs and bounds apply; a wrapper may not
  reject a value the primitive accepted.
- **Cryptography.** Untouched; no key material moves through a new type.
- **Logging and error exposure.** Rendered text is unchanged; a wrapper
  renders the inner value or the render test moves in the same commit.
- **Hot path.** Extracted state stays lock-free (P-02); a loom invariant is
  added only when an atomic or `ArcSwap` changes shape.

Feature-specific deviations are named in the feature spec.
