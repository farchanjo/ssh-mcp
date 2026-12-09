---
status: accepted
date: 2026-12-08
deciders: [Fabricio Archanjo]
consulted: []
informed: []
---

# Opt-in summary and probe flags for `ssh_sessions`

## Context and Problem Statement

`ssh_sessions` is O(N) in bytes and latency. At N=100 over loopback it emits
35,736 B (~8.9k tokens) in 4.16 s; the default `max_items` 500 extrapolates
to ~179 KB and ~21 s. Each session is rendered twice (text ~107 B and
structured JSON ~243 B; JSON is 69% at N=100). Before sorting and truncating,
`src/application/list_sessions.rs` probes every session sequentially with
`echo 1` (10 s timeout, `src/adapters/ssh/russh_adapter.rs:161`), so a
blackholed host adds 10 s and `max_items` does not reduce work. No count-only
path exists.

The wire is frozen (P-04), additions are opt-in (P-05), keys are added never
renamed (D-11). Default callers must see the same bytes.

## Decision Drivers

- P-04/P-05/D-11: the default reply stays byte-identical; new behavior is
  opt-in.
- The count is the cheap answer; the probe is the latency.
- The JSON twin is required by the MCP spec ("SHOULD also ship serialized
  JSON"), so it stays.
- The schema must remain valid for both shapes.

## Considered Options

### A. `summary` and `probe` flags, summary keeps the envelope and empties `sessions`

- `summary: bool` default false; true renders `SSH_SESSIONS: OK\nCOUNT: n`
  with no entry lines, and sets `sessions: []`, `count: 0`, `total: n` in the
  structured twin.
- `probe: bool` default true; false skips the probe and every entry renders
  `HEALTHY: unknown` (structured `healthy: null`).
- Existing keys, order and types stay; the two flags are new optional args.

### B. A separate `ssh_session_count` tool

No schema change to `ssh_sessions`. But discovery splits, the prompt/catalogue
grows, and `probe=false` still has no home unless the tool takes it too.

### C. Lower `max_items` default

Cheap to describe, but it is a P-04 default change and every caller that
relied on 500 sees fewer entries.

### D. Drop the JSON twin under `summary`

Halves the bytes. But the MCP spec says a structured result SHOULD also ship
serialized JSON, and the twin is what validators read.

## Decision Outcome

Chosen option: "Option A", because it is additive, keeps discovery in one tool and gives both savings. The owner accepted it on 2026-12-08 and settled the three decision points:

- `summary` and `probe` are independent optional booleans in
  `SshSessionsArgs`; both default to today's behavior.
- Under `summary=true`, the text block is exactly:

  ```
  SSH_SESSIONS: OK
  TOTAL: <n>
  NEXT: ssh_connect(...)
  ```

  There is no `COUNT: 0` line, so the model never misreads it. The
  structured twin is `{tool, status, sessions: [], count: 0, total: <n>,
  summary: true}`: `count` keeps its meaning (entries in `sessions`) and
  `total` is the pre-cap count.
- Under `probe=false`, `healthy` is `null` in the structured twin and each
  text line carries `health: unknown`; the list is not re-sorted by health.
- No per-agent breakdown in v1; the existing `agent_id` filter covers it and a
  breakdown can come later as another opt-in.
- The result gains `summary: bool` (serialized only when true, like the other
  optional keys).

### Decisions (owner, 2026-12-08)

1. `count` keeps its meaning: 0 under summary; `total` is N; the text uses
   `TOTAL: N` and omits `COUNT`.
2. `probe=false` renders `healthy: null` and `health: unknown` per line.
3. No per-agent breakdown in v1.

### Consequences

- Good: a count is ~constant size; `probe=false` removes the N-dependent
  latency.
- Good: default bytes and the snapshot suites are untouched.
- Bad: two flags to document and test.
- Bad: `count` is 0 in a summary reply while `total` is N; the `TOTAL` text
  line is what disambiguates.
- Bad: `probe=false` can show dead sessions until the next probed list.

## Pros and Cons of the Options

- **A** — pros: additive, keeps discovery, gives both savings. Cons: two
  flags, a schema-valid empty array.
- **B** — pros: no change to the tool. Cons: split discovery, no probe flag.
- **C** — pros: trivial. Cons: default change.
- **D** — pros: fewer bytes. Cons: spec deviation.

## More Information

Related: P-04, P-05, D-11, ADR 0011. Program entry: none. Sites:
`src/infra/mcp/args/connection.rs:85-96`,
`src/application/list_sessions.rs`,
`src/infra/mcp/render/connection.rs:312-339`, `:680-699`,
`src/infra/mcp/ssh_sessions_result.rs`.

## Refinement 2026-12-09

ADR 0023 supersedes the total-only summary shape and the "no per-agent
breakdown in v1" decision. `summary` becomes the default on `ssh_sessions`
and the four other listing tools, and its reply carries grouped `counts`
instead of a bare total. The flag names, the `probe` flag and the
independence of the two stand; the reply under `summary=false` is unchanged.
See `doc/arch/adr/0023-default-bounded-summary-listings.md`.
