---
status: accepted
date: 2026-12-07
deciders: [Fabricio Archanjo]
consulted: []
informed: []
---

# Calisthenics program governance

## Context and Problem Statement

D-05 is a block doctrine, but its source tier reports `info`
(`speckit manual --topic validators`). `speckit validate --offline` on
2026-12-07 reports 6,237 findings; five rules are recurrent in 48 of the last
50 runs and fifteen `calisthenics-code.*` rules carry the rest. The owner
instructed a full sweep, including the recurrence items and the ten
`calisthenics-code.*` rules, with an ADR per cross-layer decision.

A sweep of this size needs rules of engagement: what a feature is, in what
order features land, what proves one, and when a recurrence item is retired.
Without them, the work becomes one unreviewable branch, or a set of
suppressions that leaves the findings in place.

`constitution.maxTypeLines` is configuration: changing it would be a rule
change, and D-02 says to fix the artifact. The MSRV and the
`Cargo.toml [lints.*]` tables are equally out of scope.

## Decision Drivers

- D-02: the validator is right; the artifact is fixed.
- D-12: one concern per change; a review stays reviewable in one sitting.
- P-06: `make gates` is the definition of done for every feature.
- P-08: an ADR precedes a cross-layer or port-surface decision.
- P-04/P-05: the wire is frozen; a wire feature proves it with
  `tools-export-check` and the snapshot suites.
- P-02: a decomposed hot-path type stays lock-free.
- The five recurrence items must stop firing, not merely be demoted.

## Considered Options

- **Option A — one rule per feature, split by layer or file group, with a
  census per feature.** Recurrence rules first and smallest first; D-05 after;
  wire and port rules behind their ADRs; test-module `unwrap` last.
- **Option B — one branch per rule, all findings at once.** Fewer branches.
  A rule like `no-abbreviation` (693) or `bare-unwrap` (947) is one
  unreviewable diff.
- **Option C — suppress the rules and lower the tier.** Fastest. A
  suppression demotes to `info` and keeps the finding, so the recurrence item
  keeps firing; the code shape does not change.
- **Option D — production only, tests exempt.** Halves the work. It leaves
  947 test `unwrap` findings and 495 test abbreviations, so most rules never
  reach zero.

## Decision Outcome

Chosen option: **Option A**.

### Acceptance note (2026-12-07)

The owner accepted the program. Execution mode: feature by feature straight
through, each landed and pushed; stop only for a new owner decision or a
failure.

### Amendment 2026-12-08 (lean program)

The owner slimmed the program. This amendment supersedes rules 1, 5, 8 and 9
above where they differ:

- **One feature per rule.** A rule is one feature. Split only when it spans
  unrelated layers or exceeds a one-sitting review; the per-file-group slices
  stop.
- **Lean corpus per feature.** No `## Crew` section. An ADR only for a
  genuine cross-layer or port-surface decision; otherwise the decision lives
  in `plan.md`. Shared program rules are referenced from this ADR, not
  restated in every spec.
- **Land gate.** Before every land, `speckit missing --offline --limit 500`
  shows no new `corpus-dup`, `spec-gap`, `adr-review` or `context-rot` item
  caused by the feature.
- **Residual policy accepted.** A justified residual stays; a recurrence item
  for a rule with residuals stays open by design. The owner decided on
  2026-12-08 to continue with residuals rather than inline contracts.

### Program rules

1. **One feature, one rule, one slice.** A feature owns exactly one rule and
   one layer or file group. Above roughly 80 findings the slice is split
   before `specify`.
2. **Order.** Recurrence items first, smallest first:
   `switch.type-code`, `module.special-general-mix`, `module.pass-through`,
   `module.shallow`, `name.hard-to-describe` (production, then tests). Then
   `one-type-per-file`, `getter-setter` + `nesting-depth` + `no-else`,
   `small-entities` + `two-instance-variables` after ADR 0012,
   `wrap-primitives` + `first-class-collection` after ADR 0011,
   `no-abbreviation`, and `bare-unwrap` in tests last.
3. **Renames before moves.** A name is fixed before its file moves, except
   `switch.type-code`, which introduces the enums the later features use.
4. **No suppression.** `[constitution] suppress` is not used; a suppressed
   finding is not removed.
5. **Tests count.** Test modules are in scope. A test module may keep
   `super::`, glob imports and `#[allow(clippy::unwrap_used, reason = ...)]`
   where it already has one; the new shape is `-> Result<()>` plus `?`, or a
   local helper when a signature cannot change.
6. **Configuration is fixed.** `constitution.maxTypeLines`, the lint tables
   and the MSRV do not move. A rule that cannot reach zero without a config
   change stops and returns to the owner.
7. **Hot-path integrity.** An extraction from a hot-path type keeps the state
   lock-free (P-02); a changed atomic or `ArcSwap` shape ships a loom
   invariant.
8. **Proof per feature.** `make gates` green; zero findings for the owned
   rule in the slice; every previously retired rule still at zero; snapshot
   suites unchanged; for a wire feature, `make dev && make tools-export-check`
   with no diff; for a port feature, `findReferences` completed and every
   implementor updated.
9. **Recurrence retirement.** The rule must be at zero across the tree for
   two consecutive `speckit validate --offline` runs after the feature
   commit. `speckit missing --offline` drops the item once the 50-run window
   rolls past the last firing run. A later regression reopens the item and is
   fixed by the feature that caused it.
10. **No behavior change.** The program is a refactor. A feature that needs a
    behavior change says so in its spec and gets its own proof.

### Consequences

- Good: every review is one rule and one slice; the gate and the census are
  objective.
- Good: the recurrence items are retired by evidence, and a regression is
  visible in the next run.
- Good: the wire and the port surface move only behind an accepted ADR.
- Bad: many features (the roadmap counts 55 slices), each with a spec, a
  plan, tasks and a gate run.
- Bad: a rename or move feature has a wide mechanical diff and little new
  test value; the existing suite is the proof.
- Bad: test-module `unwrap` removal is 947 sites and lands last, so the
  largest rule stays red longest.
- Bad: a later feature can regress a retired rule; the per-feature full
  census is the cost of keeping it retired.

### Confirmation

`speckit validate --offline` reports zero for each owned rule in its slice and
keeps every retired rule at zero; `make gates` is green per feature; the
roadmap in `doc/arch/quality/code-quality-roadmap.md` is the ordered record;
`speckit missing --offline` no longer lists a retired recurrence item.

## Pros and Cons of the Options

- **A** — pros: reviewable, evidence-based, ordered by risk. Cons: many
  features; wide mechanical diffs.
- **B** — pros: fewer branches. Cons: unreviewable diffs; a failed gate
  bisects poorly.
- **C** — pros: fastest. Cons: findings stay, recurrence stays, no shape
  change.
- **D** — pros: half the work. Cons: most rules never reach zero; test code
  keeps the smell.

## More Information

Related: D-02, D-05, D-12, P-02, P-04, P-05, P-06, P-08. The ordered program
is `doc/arch/quality/code-quality-roadmap.md`. Baseline: 6,237 findings on
2026-12-07 at `acc1d06`, five recurrence items in 48 of the last 50 runs.

### Amendment 2026-12-08 (program closed)

Decider: the owner. The program stops after feature 025. F-08 slice 1 landed;
`two-instance-variables` and every later item stay documented residuals with
their master counts in the roadmap. The strict no-widening rule was upheld in
025: five extractions were reverted because they widened existing private
items (ChunkCopier, SessionCascade/CleanupCounts, InlineDispatcher,
ConnectProbe). The residual policy and the pre-land gate stand for any later
work.

## Open Decisions

- Does the owner accept a 55-feature program, or should adjacent small slices
  (for example `switch.type-code` and `special-general-mix`) share a feature?
- Is the two-run zero rule the right retirement bar, or does the owner want a
  longer window?
- May a feature use `#[expect(..., reason = ...)]` on a test module instead of
  converting the signature, or is the `Result` conversion mandatory?

Reviewed: 2026-12-08

Review note: re-read against master; the 2026-12-08 amendment now governs: one feature per rule, lean corpus, no new missing item before land, residuals accepted.
