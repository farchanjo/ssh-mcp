# Code Quality Roadmap

Status: accepted 2026-12-07 — execution open, feature by feature
Date: 2026-12-07
Owner: spec-lead (corpus), implement-lead (code), owner (decisions)

## Purpose

This roadmap turns the five recurrent `speckit validate` items and the ten
`calisthenics-code.*` rules of D-05 into an ordered program of small features.
Each feature owns one rule and one reviewable slice; no feature is a
repository-wide rewrite. The program exists because the rules are block
doctrines (D-05) whose source tier reports `info` today, so a clean sweep is
the only way to retire the recurrence items and keep them retired.

The roadmap is the plan, not the rule. `doc/arch/memory/constitution.md` stays
the mandate, `speckit validate` stays the census, and the artifact is fixed
when a rule is right (D-02).

## Baseline

Measured on 2026-12-07 from `master` at `acc1d06` with
`speckit validate --offline`: 6,237 findings. After features 011 and 012 the
same census reads 6,272: `switch.type-code` and `module.special-general-mix`
are zero, `module.shallow` is 60 (+2: `command.rs`, `command_async.rs`) and
`one-type-per-file` is 110 (+6: feature 012 split files); the rest of the
delta is files that fell inside the validator scan horizon. Feature 013
retired eight `module.pass-through` sites; feature 014 retired five more and
recorded four residuals, so the rule reads 13, of which 9 are the fake slice.
The five recurrence items fire in 48 of the last 50 runs
(`speckit missing --offline`). Counts below are findings, not files, unless a
column says otherwise.

**Residual policy.** A flagged forward that is the right design is recorded
as an accepted residual with its reason; it is not inlined to dodge the
detector. Consequently `module.pass-through` will not clear while the four
non-fake residuals stand, and the owner decides at the end of phase R whether
to accept that or to inline a contract.

| Rule | Findings | Production | Test modules | Files |
| --- | ---: | ---: | ---: | ---: |
| `switch.type-code` | 0 | 0 | 0 | 0 |
| `module.special-general-mix` | 0 | 0 | 0 | 0 |
| `module.pass-through` | 13 | 13 | 0 | 9 |
| `module.shallow` | 60 | 60 | 0 | 60 |
| `name.hard-to-describe` | 1,268 | 367 | 901 | 186 |
| `calisthenics-code.one-type-per-file` | 110 | 110 | 0 | 110 |
| `calisthenics-code.getter-setter` | 36 | 23 | 13 | 16 |
| `calisthenics-code.nesting-depth` | 26 | 23 | 3 | 9 |
| `calisthenics-code.no-else` | 161 | 157 | 4 | 62 |
| `calisthenics-code.small-entities` | 174 | 164 | 10 | 79 |
| `calisthenics-code.two-instance-variables` | 65 | 61 | 4 | 24 |
| `calisthenics-code.wrap-primitives` | 545 | 545 | 0 | 74 |
| `calisthenics-code.first-class-collection` | 36 | 36 | 0 | 8 |
| `calisthenics-code.no-abbreviation` | 693 | 198 | 495 | 108 |
| `calisthenics-code.bare-unwrap` | 949 | 2 | 947 | 61 |

Layer split (top directory of the finding) for the rules that need it:

| Rule | domain | ports | application | adapters | infra | embed | composition |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `one-type-per-file` | 13 | 7 | 25 | 39 | 12 | 6 | 2 |
| `small-entities` | 8 | 3 | 34 | 90 | 34 | 2 | 3 |
| `two-instance-variables` | 1 | 0 | 4 | 46 | 7 | 4 | 3 |
| `no-else` | 0 | 1 | 12 | 109 | 32 | 6 | 1 |
| `nesting-depth` | 0 | 0 | 6 | 19 | 0 | 1 | 0 |
| `no-abbreviation` | 21 | 0 | 86 | 442 | 62 | 78 | 4 |

The adapter subtotals that drive a split are in the feature table: `rsync`
165 abbreviations, 55 `else`, 23 small entities and 16 two-variable types;
`subscription` 190 abbreviations, 23 small entities and 12 two-variable
types; `ssh` 18 `else` and 12 small entities. `src/infra/mcp` concentrates
276 wrap-primitive findings, 85 `else`/small-entity findings and 93
hard-to-describe names.

## Ordering

The order follows four rules:

1. **Recurrence before D-05.** The five items are already red in 48 of 50
   runs; each one clears only after the rule stops firing for two consecutive
   `speckit validate` runs. Retiring them first shortens the red window.
2. **Small before large.** `switch.type-code` (3), `special-general-mix` (4)
   and `pass-through` (26) land before `shallow` (58) and the 1,268-name
   sweep. Each is a complete feature with its own gate.
3. **Decision before code.** A wire change waits for ADR 0011; a port rename
   waits for ADR 0013; the `UseCases` split waits for ADR 0012; module and
   type moves wait for ADR 0014; the program gate is ADR 0015.
4. **Low blast radius before high.** Domain- and port-local work precedes
   adapter work; `src/infra/mcp` wire types come after the domain and port
   value objects exist; test-module `unwrap` removal is last because it
   touches 947 sites and no production behavior.

Renames (`name.hard-to-describe`, `getter-setter`) run before moves
(`one-type-per-file`, `special-general-mix`) so a file is not renamed after it
moves. The one exception is `switch.type-code`, which introduces the enums
the later rename and move features then use.

## Definition of done (every feature)

- One rule, one reviewable slice; the spec names the exact files and the
  census for the slice.
- `make gates` green in the dev profile (P-06, P-07): format check, dev
  clippy `-D warnings`, lib suite, integration suite.
- `speckit validate --offline` reports zero findings for the owned rule in the
  slice. A recurrence rule additionally stays at zero for two consecutive
  validate runs; later features may not raise a retired rule above zero.
- No `#[allow]`, no `#[expect]`, no waiver and no `constitution.maxTypeLines`
  change. The `Cargo.toml [lints.*]` tables and the MSRV stay put.
- Snapshot suites `tests/v4_smoke.rs`, `tests/v5_smoke.rs`,
  `tests/v6_resume_smoke.rs` and `tests/v7_rsync_smoke.rs` stay unchanged and
  green.
- Wire-touching features run `make dev && make tools-export-check` and leave
  `docs/tool-catalog.json` byte-identical; a diff is a wire change and needs
  the ADR 0011 fallback decision.
- Port-touching features use `findReferences` before a rename and update every
  implementor, fake and call site in the same commit.
- Renamed tests keep their proof role; the Gherkin scenario and the `spec.md`
  acceptance citation move with the name. A move greps every `doc/arch/**`
  citation for the moved module path and updates it.
- Full unfiltered `speckit verify` is green (0 failed, 0 unbound). A filtered
  run can hide another feature's citation that this feature's move broke.
- Hot-path state stays lock-free (P-02); an extracted type is `Copy` or
  `Arc`-owned and adds no `Mutex`/`RwLock`.

## Features

`Wire` and `Port` say whether the feature can change the frozen MCP wire or a
port surface. `ADR` names the decision that must be accepted first. Risk is
low, medium or high on blast radius and rollback difficulty.

### Phase R — recurrence retirement

| ID | Slug | Rule | Scope | Depends on | Wire | Port | ADR | Risk | Proof |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| F-01 | `switch-type-code-enums` | `switch.type-code` | 3 sites: `src/domain/lifecycle.rs:83` (`from_u8`), `src/adapters/rsync/wire/io.rs:132` (`from_wire`), `src/adapters/serial/state.rs:538` (`into_tokio_data_bits`) | ADR 0015 | no (rsync bytes fixed) | no | 0015, 0016 | medium | unit round-trip tests per site; validate count 3 -> 0 on two runs; v7 snapshot unchanged |
| F-02 | `module-special-general-split` | `module.special-general-mix` | 4 files: `adapters/lifecycle/leak_watcher.rs`, `adapters/notifier/rmcp_peer.rs`, `adapters/ssh/internal/client.rs`, `application/subscription_admin.rs` | ADR 0014 | no | no | 0014, 0017 | medium | module split with `crate::` imports (D-06); existing tests green; count 4 -> 0 |
| F-03a | `pass-through-domain-ports` | `module.pass-through` | 8 sites: `domain/rsync.rs` 4 (`with_files_total`, `with_bytes_total`, `record_file_deleted`, `record_file_failed`), `domain/session.rs` 2, `ports/connect_flight.rs` 2 | F-01 | no | no | 0015 | medium | deepen the wrappers; 8 -> 0; the three residual `complete`/`fail`/`cancel` move to F-03b |
| F-03b | `pass-through-adapters` | `module.pass-through` | 13 sites: 4 accepted non-fake residuals (`clock/fake.rs` `set`, `sftp/russh_sftp_adapter.rs` `register`, `subscription/flush_state.rs` `mark_dirty`, `subscription/subscriber_lane.rs` `set_inline_push`) and 9 fakes (`ssh/fake.rs` 6, `rsync/fake/transport.rs` 2, `sftp/fake.rs` 1) | F-03a | no | no | 0015, 0019 | medium | fake forwards become the fake's decision; the 4 residuals stay with reasons; count 13 -> 4, then the owner decides whether the recurrence can clear |
| F-04a | `shallow-ports-application` | `module.shallow` | 12 files: `ports/` 8, `application/` 4 | F-03b | no | no | 0014 | medium | fold or widen; count under `ports/` and `application/` -> 0 |
| F-04b | `shallow-adapters-runtime` | `module.shallow` | 23 files: `adapters/repo/` 6, `adapters/ssh/` 3 plus `internal/command.rs` and `internal/command_async.rs` (feature 012), `adapters/sftp/` 3, `adapters/rsync/` 9 | F-04a | no | no | 0014 | medium | fold or widen; count under those trees -> 0 |
| F-04c | `shallow-adapters-services` | `module.shallow` | 12 files: `adapters/subscription/` 6, `adapters/lifecycle/` 2, `adapters/config/` 1, `adapters/notifier/` 1, `adapters/auth/` 1, `adapters/connect_flight/` 1 | F-04b | no | no | 0014 | medium | fold or widen; count under those trees -> 0 |
| F-04d | `shallow-infra-embed-composition` | `module.shallow` | 13 files: `infra/mcp/` 5, `embed/` 5, `composition/` 3 | F-04c | no | no | 0014 | medium | fold or widen; count 58 -> 0 on two runs |
| F-05a | `names-production-domain-ports` | `name.hard-to-describe` | all production findings under `src/domain/` (21) and `src/ports/` | F-04d | no | no | 0015 | medium | rename with `findReferences`; public paths updated; count under both trees -> 0 |
| F-05b | `names-production-application` | `name.hard-to-describe` | all production findings under `src/application/` (86) | F-05a | no | no | 0015 | medium | same; count -> 0 |
| F-05c | `names-production-adapters-rsync-ssh` | `name.hard-to-describe` | production findings under `src/adapters/rsync/` and `src/adapters/ssh/` | F-05b | no | no | 0015 | medium | same; count under both trees -> 0 |
| F-05d | `names-production-adapters-rest` | `name.hard-to-describe` | production findings under the remaining `src/adapters/` trees | F-05c | no | no | 0015 | medium | same; all adapter production names -> 0 |
| F-05e | `names-production-infra-embed-composition` | `name.hard-to-describe` | production findings under `src/infra/` (62), `src/embed/` (78), `src/composition/` (4) | F-05d | no (render names only) | no | 0015 | medium | same; production total 367 -> 0 |
| F-05f | `names-tests-config-memory` | `name.hard-to-describe` | test-module findings under `src/adapters/config/internal/mod.rs` (192) and `src/adapters/config/memory.rs` (27) | F-05e | no | no | 0015 | low | rename test helpers/bindings; count under both -> 0 |
| F-05g | `names-tests-subscription` | `name.hard-to-describe` | test-module findings under `src/adapters/subscription/` | F-05f | no | no | 0015 | low | same; count under the tree -> 0 |
| F-05h | `names-tests-rsync-wire` | `name.hard-to-describe` | test-module findings under `src/adapters/rsync/wire/` | F-05g | no | no | 0015 | low | same; count under the tree -> 0 |
| F-05i | `names-tests-rest` | `name.hard-to-describe` | remaining test-module findings (`infra/mcp`, `embed`, `application`, other adapters) | F-05h | no | no | 0015 | low | same; test total 901 -> 0 on two runs |

### Phase C1 — one type per file and control flow

| ID | Slug | Rule | Scope | Depends on | Wire | Port | ADR | Risk | Proof |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| F-06a | `one-type-domain-ports` | `one-type-per-file` | 20 findings: `domain/` 13, `ports/` 7 | F-05i | no | no (module paths only) | 0014 | medium | move the second type to its own module with `crate::` imports; count under both -> 0 |
| F-06b | `one-type-application` | `one-type-per-file` | 25 findings under `application/`, plus the feature 012 subscription split files | F-06a | no | no | 0014 | medium | same |
| F-06c | `one-type-adapters-rsync-ssh` | `one-type-per-file` | 23 findings: `adapters/rsync/` 15, `adapters/ssh/` 8, plus the feature 012 `command.rs`/`command_async.rs` | F-06b | no | no | 0014 | medium | same |
| F-06d | `one-type-adapters-rest` | `one-type-per-file` | 16 findings under the remaining adapters | F-06c | no | no | 0014 | medium | same |
| F-06e | `one-type-infra-embed-composition` | `one-type-per-file` | 20 findings: `infra/` 12, `embed/` 6, `composition/` 2 | F-06d | no | no | 0014 | medium | same; total 104 -> 0 |
| F-07a | `noun-port-methods` | `getter-setter` | 3 port methods and every implementor/fake/caller: `RsyncSftpFsPort::set_metadata`, `SubscriberLanePort/LocalSubscriberLaneAsync::set_filter`, `set_inline_push`; rmcp `get_info`/`get_prompt` excepted | ADR 0013, F-06e | no | yes | 0013 | high | `findReferences` per method; all implementors updated; count in `ports/` and the three adapters -> 0 |
| F-07b | `noun-method-names` | `getter-setter` | remaining 30 findings: application render helpers, domain setters, fake adapters, `get_or_mint`, `get_with_fingerprint`, `get_prompt` renderer, test names | F-07a | no | no | 0013 | medium | rename with references; test names move with their citations; total 36 -> 0 |
| F-07c | `nesting-adapters` | `nesting-depth` | 19 findings under `adapters/` | F-07b | no | no | 0015 | medium | extract the nested block or return early; count under the tree -> 0 |
| F-07d | `nesting-application-embed` | `nesting-depth` | 7 findings: `application/` 6, `embed/` 1 | F-07c | no | no | 0015 | low | same; total 26 -> 0 |
| F-08a | `no-else-adapters-rsync` | `no-else` | 55 findings under `adapters/rsync/` | F-07d | no | no | 0015 | medium | invert and early-return; count under the tree -> 0 |
| F-08b | `no-else-adapters-sftp-ssh` | `no-else` | 37 findings: `adapters/sftp/` 19, `adapters/ssh/` 18 | F-08a | no | no | 0015 | medium | same |
| F-08c | `no-else-adapters-rest` | `no-else` | 8 findings under the remaining adapters | F-08b | no | no | 0015 | low | same |
| F-08d | `no-else-infra` | `no-else` | 32 findings under `infra/` | F-08c | no | no | 0015 | medium | same; render tests stay green |
| F-08e | `no-else-application-embed` | `no-else` | 20 findings: `application/` 12, `embed/` 6, `composition/` 1, `ports/` 1 | F-08d | no | no | 0015 | low | same; total 161 -> 0 on two runs |

### Phase C2 — entity size and state

| ID | Slug | Rule | Scope | Depends on | Wire | Port | ADR | Risk | Proof |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| F-09a | `use-cases-decomposition` | `small-entities` (`UseCases` 37 fields) | `composition/mod.rs`, `composition/prod.rs`, `composition/fixtures.rs`, every `UseCases<...>` site in `infra/mcp/` | ADR 0012, F-08e | no | no | 0012 | high | grouped sub-structs and accessors; compile-time wiring preserved; existing tests green; the 37-field finding gone |
| F-09b | `small-entities-structs` | `small-entities` | struct-field findings (limit 7): `adapters/` 10, `application/` 10, `domain/` 8, `ports/` 3, `infra/` 2, `embed/` 2, `composition/` 1 | F-09a | no | no | 0012 | high | extract value objects; wire types follow ADR 0011 |
| F-09c | `small-entities-impl-adapters` | `small-entities` | impl-block findings (limit 50 lines) under `adapters/` | F-09b | no | no | 0015 | high | split the impl along its responsibilities; count under the tree -> 0 |
| F-09d | `small-entities-impl-rest` | `small-entities` | impl-block findings under `application/`, `infra/`, `domain/`, `embed/` | F-09c | no | no | 0015 | medium | same; total 174 -> 0 |
| F-09e | `two-variables-adapters` | `two-instance-variables` | 46 findings under `adapters/` | F-09d | no | no | 0012 | high | extract the state that moves together; hot-path types stay lock-free |
| F-09f | `two-variables-rest` | `two-instance-variables` | 19 findings: `infra/` 7, `application/` 4, `embed/` 4, `composition/` 3, `domain/` 1 | F-09e | no | no | 0012 | medium | same; total 65 -> 0 on two runs |

### Phase C3 — wire value objects and collections

| ID | Slug | Rule | Scope | Depends on | Wire | Port | ADR | Risk | Proof |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| F-10a | `wire-args-connection-execute` | `wrap-primitives` | `infra/mcp/args/connection.rs`, `execute.rs` | ADR 0011, F-09f | yes | no | 0011 | high | transparent newtypes, no doc comment on the wrapper; `make tools-export-check` unchanged; snapshots unchanged |
| F-10b | `wire-args-shell-sftp-forward` | `wrap-primitives` | `infra/mcp/args/shell.rs`, `sftp.rs`, `forward.rs` | F-10a | yes | no | 0011 | high | same |
| F-10c | `wire-args-rsync-serial-subscription` | `wrap-primitives` | `infra/mcp/args/rsync.rs`, `serial.rs`, `subscription.rs`, `mod.rs` | F-10b | yes | no | 0011 | high | same |
| F-10d | `wire-results` | `wrap-primitives` | `infra/mcp/results.rs` | F-10c | yes | no | 0011 | high | same; serializer output byte-identical |
| F-10e | `wire-collections` | `first-class-collection` | 23 findings in `infra/mcp/args/` 3 and `infra/mcp/results.rs` 20 | F-10d | yes | no | 0011 | high | collection wrapper with `Deref`/`IntoIterator`; schema unchanged |
| F-10f | `primitives-domain-ports` | `wrap-primitives` | public fields under `domain/` and `ports/` | F-10e | no | yes (port fields) | 0011 | high | value objects with `#[repr(transparent)]` where hot; count under both -> 0 |
| F-10g | `primitives-application` | `wrap-primitives` | public fields under `application/` | F-10f | no | no | 0011 | medium | same; count under the tree -> 0 |
| F-10h | `primitives-adapters-embed` | `wrap-primitives` | public fields under `adapters/` and `embed/`, plus the two `tool_router` collections | F-10g | no (rsync wire values fixed) | no | 0011 | high | same; total 545 + 36 -> 0 on two runs |

### Phase C4 — names and unwrap in tests

| ID | Slug | Rule | Scope | Depends on | Wire | Port | ADR | Risk | Proof |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| F-11a | `abbreviations-domain-ports-application` | `no-abbreviation` | 107 findings: `domain/` 21, `application/` 86 | F-10h | no | no | 0015 | medium | rename bindings with references; count under both -> 0 |
| F-11b | `abbreviations-subscription` | `no-abbreviation` | 190 findings under `adapters/subscription/` | F-11a | no | no | 0015 | medium | same |
| F-11c | `abbreviations-rsync` | `no-abbreviation` | 165 findings under `adapters/rsync/` | F-11b | no (local bindings only) | no | 0015 | medium | same |
| F-11d | `abbreviations-adapters-rest` | `no-abbreviation` | 83 findings: `adapters/config/` 29, `lifecycle/` 28, `ssh/` 10, `sftp/` 10, `serial/` 3, `clock/` 3 | F-11c | no | no | 0015 | medium | same |
| F-11e | `abbreviations-embed` | `no-abbreviation` | 78 findings under `embed/` | F-11d | no | no | 0015 | medium | same |
| F-11f | `abbreviations-infra-composition` | `no-abbreviation` | 66 findings: `infra/` 62, `composition/` 4 | F-11e | no | no | 0015 | medium | same; total 693 -> 0 on two runs |
| F-12a | `unwrap-tests-config` | `bare-unwrap` (test) | 313 findings in `adapters/config/internal/mod.rs` and `memory.rs` test modules | F-11f | no | no | 0015 | medium | `-> Result<()>` plus `?`, or a local helper; count under both -> 0 |
| F-12b | `unwrap-tests-subscription` | `bare-unwrap` (test) | test-module findings under `adapters/subscription/` | F-12a | no | no | 0015 | medium | same |
| F-12c | `unwrap-tests-infra-mcp` | `bare-unwrap` (test) | 93 findings in `infra/mcp/tool_router.rs` tests | F-12b | no | no | 0015 | medium | same |
| F-12d | `unwrap-tests-rsync-wire` | `bare-unwrap` (test) | test-module findings under `adapters/rsync/wire/` | F-12c | no | no | 0015 | medium | same |
| F-12e | `unwrap-tests-rest` | `bare-unwrap` (test) | remaining test-module findings | F-12d | no | no | 0015 | medium | same; total 949 -> 0; the 2 production sites go in F-12a |

## Recurrence retirement

A recurrence item is retired only by evidence, never by suppression:

1. The owning feature reaches zero findings for the rule in its slice.
2. Two consecutive `speckit validate --offline` runs report zero for the rule
   across the whole tree. The runs happen after the feature commit.
3. `speckit missing --offline` no longer lists the item after the history
   window rolls past the last firing run (50 runs).
4. Every later feature re-runs `speckit validate --offline` and fixes its own
   regression of a retired rule before its commit. A regression reopens the
   item; the fix lands in the feature that caused it.

`[constitution] suppress` is not used: a suppressed finding is demoted to
`info`, not removed, so the count would not reach zero.

## Risks

| Risk | Mitigation |
| --- | --- |
| The wire drifts while primitives are wrapped | ADR 0011 makes `#[serde(transparent)]` plus a metadata-free `JsonSchema` derive the only accepted shape; `make tools-export-check` and the four snapshot suites are per-feature gates |
| A port rename breaks a fixture or a hidden implementor | `findReferences` before each rename; every implementor, fake and call site is in the same commit; `make check` compiles every target with fixtures |
| The `UseCases` split destabilizes the composition root | ADR 0012 settles the grouping and the accessor shape; the split is one feature; the compile-time wiring is the proof |
| A module move breaks D-06 | ADR 0014 requires `crate::` imports in production; tests may keep `super::` |
| A rename or move changes a proof citation | The scenario and the `spec.md` citation move in the same commit; `speckit verify` is green |
| A refactor reintroduces a retired rule | The definition of done re-runs the full census and fixes regressions |
| Review fatigue across 55 features | Each feature is one rule and one slice; commits stay Angular and small (D-12) |

## Stop conditions

- A wire diff that cannot be explained by annotations alone stops the feature
  and returns to the owner under ADR 0011.
- A hot-path type that would need a lock to decompose stops and is recorded
  in the feature plan.
- A rule that cannot reach zero without changing `constitution.maxTypeLines`
  stops and returns to the owner; the config stays as it is.
- A feature that would exceed roughly 80 findings is split before `specify`.

## Out of scope

- `constitution.maxTypeLines` and the `Cargo.toml [lints.*]` tables.
- MSRV, dependency versions and the lockfile.
- MCP `2026-07-28` adoption.
- Behavior changes: the program is a refactor, proven by the unchanged suites.
- New tests beyond the proofs a feature names; coverage growth is separate.

## Security Requirements

- **Data sensitivity.** No new data class. Value objects wrap the same bytes
  the wire already carries; a redacted value stays redacted.
- **Authentication and authorization.** No change to the auth chain, the
  session identity or the tool authorization path. Port renames keep the same
  signatures and call order.
- **Input validation.** A wire newtype validates exactly where its primitive
  did; a transparent wrapper may not add a rejection a client did not see
  before the feature.
- **Cryptography in transit and at rest.** Untouched; no key material moves
  through a new type.
- **Logging and error exposure.** Renames keep the rendered text; a newtype's
  `Display`/`Debug` must render the inner value, or the render test that pins
  the line is updated in the same commit.
- **Hot-path integrity.** Extracted hot-path state stays lock-free (P-02); a
  loom invariant is added only when an atomic or `ArcSwap` changes shape.
