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
are zero, `module.shallow` is 68 (F-04 folded six; F-06 added the extraction trade) and
`one-type-per-file` is 110 (+6: feature 012 split files); the rest of the
delta is files that fell inside the validator scan horizon. Feature 013
retired eight `module.pass-through` sites; feature 014 retired five more and
recorded four residuals, so the rule reads 13, of which 9 are the fake slice.
The five recurrence items fire in 48 of the last 50 runs
(`speckit missing --offline`). Counts below are findings, not files, unless a
column says otherwise.

**Program closed 2026-12-08.** The owner stopped the program after feature
025. F-08 slice 1 landed; everything after it stays documented as residuals
with its master count after 025: `two-instance-variables` 65, remaining
`small-entities` 173, `wrap-primitives` 540, `first-class-collection` 36,
`no-abbreviation` 693, `bare-unwrap` 947 in tests. The strict no-widening
rule was upheld in 025 by owner decision (five types reverted).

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
| `module.shallow` | 68 | 68 | 0 | 68 |
| `name.hard-to-describe` | 878 | 11 | 867 | 186 |
| `calisthenics-code.one-type-per-file` | 54 | 54 | 0 | 54 |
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

### Phase R — remaining recurrence items

One feature per rule. F-01 to F-03 are landed; F-03 is closed with 13
accepted residuals (4 non-fake from 014, 9 fake from 015) and
`module.pass-through` stays open by design. The rest follow the lean program
amendment of 2026-12-08.

| ID | Rule | Scope | Wire | Port | Risk | Proof |
| --- | --- | --- | --- | --- | --- | --- |
| F-04 | `module.shallow` | 60 -> 55; 6 folds, 16 residuals, 39 group residuals | no | no | medium | closed; `special-general-mix` stays 0, `one-type-per-file` 110 -> 109 (two retired, one new at `notifier/rmcp_peer.rs:186`) for F-06 |
| F-05 | `name.hard-to-describe` | closed: production 362 -> 11; tests 921 -> 867; 878 residuals total | no | no | medium | mechanical test rule; total 1,279 -> 878; residuals stay open by policy |

ADR number 0020 was retired unused with 015; F-05 uses 0021.

### Phase C — remaining D-05 rules

| ID | Rule | Scope | Wire | Port | Risk | Proof |
| --- | --- | --- | --- | --- | --- | --- |
| F-06 | `one-type-per-file` | closed: 109 -> 54; residuals by policy (slice 2: 50 residual files + 4 slice-1) | no | no | medium | zero-widening rule; 7 doc-link residuals in results.rs; shallow trade 56 -> 68, 16 residuals; master has 17 pre-existing Windows errors, open item |
| F-07 | `getter-setter` + `nesting-depth` + `no-else` | F-07a closed: getter-setter 28 -> 2 (rmcp residuals), nesting 25 -> 0; F-07 closed: no-else 157 -> 78 (78 residuals by policy), getter-setter 28 -> 2, nesting 25 -> 0 | no | port renames per ADR 0013 | high | F-07 closed; all three rules at their residual counts |
| F-08 | `small-entities` + `two-instance-variables` | slice 1 done: 175 -> 173 (6 changes, 169 residuals); `two-instance-variables` 64 -> 65 stays | no | no | high | owner closed the program after 025 |
| F-09 | `wrap-primitives` + `first-class-collection` | 540 + 36 residual | yes | port fields | high | ADR 0011; not started |
| F-10 | `no-abbreviation` | 693 residual | no | no | medium | not started |
| F-11 | `bare-unwrap` in tests | 947 residual | no | no | medium | not started |

## Recurrence retirement

A recurrence item is retired only by evidence, never by suppression:

1. The owning feature retires the rule or records each justified residual.
2. A cleared rule stays at zero for two consecutive `speckit validate
   --offline` runs. A rule with residuals stays open by design (owner decision
   of 2026-12-08) and is listed with its reasons.
3. `speckit missing --offline --limit 500` shows no new `corpus-dup`,
   `spec-gap`, `adr-review` or `context-rot` item caused by the feature.
4. Every later feature re-runs `speckit validate --offline` and fixes its own
   regression of a retired rule before its commit. A regression reopens the
   item; the fix lands in the feature that caused it.

`[constitution] suppress` is not used: a suppressed finding is demoted to
`info`, not removed, so the count would not reach zero.

**Residual policy.** A flagged forward that is the right design is recorded
with its reason, not inlined to dodge the detector. The four non-fake
residuals from 014 and the fake residuals from 015 stay; phase R closes with
`module.pass-through` open by decision.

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
