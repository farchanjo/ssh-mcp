# Tasks: Split The Oversized Structs And Impl Blocks

## Task Breakdown

Program: ADR 0015; wire: ADR 0011; UseCases: ADR 0012. Census first; no
widening; no new `allow`/`expect`; hot path stays lock-free; absolute
in-worktree writes. Build rules: `CARGO_BUILD_JOBS=4`, dev profile, nextest
only, `make gates`.

- [x] **T001 Commit the census.**
  - **Files:** `plan.md` only.
  - **Requirements:** FR-001, I-1.
  - **Agent:** implement-lead.
  - **Do:** record file, kind, decision and residual class for all 175.
  - **LSP:** `documentSymbol`.
  - **Check:** 175 rows; validate green.

- [x] **T002 Extract the wide structs.**
  - **Files:** the files the census marks extract.
  - **Requirements:** FR-002, I-2, I-3.
  - **Agent:** implement-lead.
  - **Do:** extract a coherent value object; keep visibility and behavior;
    wire DTOs only if the schema stays identical.
  - **Check:** tests pass; `make gates`.

- [x] **T003 Split the long impl blocks.**
  - **Files:** the files the census marks split.
  - **Requirements:** FR-002, I-2.
  - **Agent:** implement-lead.
  - **Do:** split by responsibility; keep private helpers private; keep the
    hot-path atomics unchanged.
  - **Check:** tests pass; `make gates`.

- [x] **T004 Full proof.**
  - **Files:** none.
  - **Requirements:** FR-003, I-4, I-5.
  - **Agent:** implement-lead.
  - **Do:** run the full proof set and focused suites; record per-rule
    totals. Missing feed has no new item; requalify any moved test citation.
  - **Runs:** 6 changes, 169 residuals; kept `MuxCounters`, `TransportSelector`, `RsyncCounters`, `RsyncEntry.meta`; reverted five widening extractions by owner decision. small 175 -> 173; one-type 54 -> 53; wrap 545 -> 540; function.long 584 -> 583; shallow 68 -> 69; two-instance 64 -> 65; allow/expect 175 = master. Gates 2,469 / 2,732; verify 205/205; validate green; regression fixed (inline-lane gate) with `record_tail_bytes_notifies_an_opted_in_inline_lane_once`.
  - **Check:** every command exits 0; no retired rule rose.

- [x] **T005 Commit.** See `doc/arch/sdd/013-remove-the-eleven-module-pass-through-forwards-in-the-domain/tasks.md` for the commit shape.
  - **Files:** all of T001 to T004.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "refactor(domain): split oversized entities"`, commit.
  - **Commit:** pending.

## Dependencies

- T001 precedes T002 and T003; T004 follows both; T005 follows.
- Slice 026 takes `two-instance-variables`.
