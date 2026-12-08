# Tasks: Apply ADR 0013 To Getter-Setter Names And Flatten Nesting

## Task Breakdown

Policy: ADR 0013; program: ADR 0015. No widening; no new `allow`/`expect`;
absolute paths inside the worktree. Build rules: `CARGO_BUILD_JOBS=4`, dev
profile, nextest only, `make gates`.

- [x] **T001 Commit the census.**
  - **Files:** `plan.md` only.
  - **Requirements:** FR-001, I-1.
  - **Agent:** implement-lead.
  - **Do:** record rule, file, item and decision for all 53.
  - **LSP:** `documentSymbol`; `findReferences`.
  - **Check:** 53 rows; validate green.

- [x] **T002 Rename the getter-setter sites.**
  - **Files:** the files the census marks rename.
  - **Requirements:** FR-002, I-2, I-3.
  - **Agent:** implement-lead.
  - **Do:** noun form with `findReferences`; keep the rmcp methods; move a
    test name with its citation; no abbreviation or vague word.
  - **LSP:** `findReferences` per site.
  - **Check:** tests pass; `make gates`.

- [x] **T003 Flatten the nesting sites.**
  - **Files:** the files the census marks flatten.
  - **Requirements:** FR-003, I-2.
  - **Agent:** implement-lead.
  - **Do:** early return or private extraction; the helper stays private.
  - **LSP:** `documentSymbol`.
  - **Check:** nesting-depth is zero in the slice; `make gates`.

- [x] **T004 Full proof.**
  - **Files:** none.
  - **Requirements:** FR-004, I-4, I-5.
  - **Agent:** implement-lead.
  - **Do:** run the full proof set (gate, no-default-features, all-features,
    e2e-vm, Windows, doc baseline, catalogue, full verify, validate twice,
    widening check, allow/expect, per-rule totals). Missing feed has no new
    item.
  - **Runs:** getter-setter 28 -> 2 (rmcp residuals); nesting 25 -> 0; watched rules unchanged (one-type 54, shallow 68, pass-through 13, mix 0, switch 0, name 581, no-abbreviation 589). Gates green; all-features/no-default-features/e2e-vm green; Windows 16 = master; doc 86 = baseline; allow/expect 175; catalogue unchanged; verify 196/196; validate green. Renamed filter tests requalified; ADR 0013 review note added with post-0014 paths.
  - **Check:** every command exits 0; no `#[allow]`/`#[expect]` added.

- [x] **T005 Commit.** (task shape: `doc/arch/sdd/017-census-and-rename-the-production-names-name-hard-to-describe/tasks.md`)
  - **Files:** all of T001 to T004.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "refactor(names): noun methods and shallow blocks"`, commit.
  - **Commit:** pending.

## Dependencies

- T001 precedes T002 and T003; T004 follows both; T005 follows.
- Slice 023 takes `no-else`.
