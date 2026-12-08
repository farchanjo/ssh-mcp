# Tasks: Apply The Mechanical Word Drop Rule To The Remaining Non-Adapter Tests

## Task Breakdown

Rule: 018 plan and the roadmap. Renames only; cited names stay; body,
attribute and runtime unchanged. Build rules: `CARGO_BUILD_JOBS=4`, dev
profile, nextest only, `make gates`.

- [x] **T001 Census the non-adapter names.**
  - **Files:** `plan.md` only.
  - **Requirements:** FR-001, I-1.
  - **Agent:** implement-lead.
  - **Do:** list every finding with citation status and decision; run the
    018 checker.
  - **Check:** every finding listed; zero violations.

- [x] **T002 Apply the mechanical renames.**
  - **Files:** the modules the census marks rename.
  - **Requirements:** FR-002, I-2, I-4.
  - **Agent:** implement-lead.
  - **Do:** rename only where the rule produces the name; keep the body; move
    every citation.
  - **Check:** tests pass; full `speckit verify` 0/0; `make gates`.

- [x] **T003 Record the residuals and prove the gate.**
  - **Files:** `plan.md`, the roadmap.
  - **Requirements:** FR-003, I-3, I-5.
  - **Agent:** implement-lead.
  - **Do:** record each residual with its reason; run the gate, full verify,
    validate twice; record the count. Missing feed has no new item.
  - **Runs:** 284 flagged, 9 kept, 275 residuals (77 cited, 87 no filler, 100 above detector, 11 production); total 887 -> 878; `no-abbreviation` 693 and `name.vague` 16 unchanged; gates green (2,465 / 2,728); catalogue unchanged; full verify 184/184; validate green.
  - **Check:** every command exits 0; no `#[allow]`/`#[expect]`.

- [x] **T004 Commit.**
  - **Files:** all of T001 to T003.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "test(tests): apply the mechanical name rule"`, commit.
  - **Commit:** pending.

## Dependencies

- T001 precedes T002; T003 follows T002; T004 follows.
