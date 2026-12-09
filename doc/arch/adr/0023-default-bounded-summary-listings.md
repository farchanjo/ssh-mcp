---
status: accepted
date: 2026-12-09
deciders: [Fabricio Archanjo]
consulted: []
informed: []
---

# Default bounded summary listings

## Context and Problem Statement

Five MCP tools answer with a full per-entry listing: `ssh_sessions`,
`ssh_commands`, `sub_list`, `serial_scan` and `serial_active`. Each entry is
rendered twice, as a text line and as a structured JSON object, so a caller
that only needs the shape of the inventory pays O(N) bytes and tokens for
entries it does not read. `ssh_sessions` already carries an opt-in `summary`
boolean from v7.3.0 (ADR 0022); it defaults to `false`, so the cheap path is
the one a caller must discover. A count-only summary is already the cheapest
observable signal this server can produce, and the four other listing tools
have no equivalent.

The owner decided that a bounded, grouped summary becomes the default on all
five tools, with per-entry details returned only for an explicit
`summary=false`. The wire is a frozen contract (P-04) and additions are opt-in
(P-05), so a default flip is a breaking change that needs this record before
the code. The summary aggregates fields the detail reply already exposes, so
the aggregate reveals no new data.

## Decision Drivers

- Discovery is usually about the shape of the inventory, not the entries.
- The detail reply is emitted on two channels (text and structured), so its
  cost is paid twice.
- A grouped count is bounded by the number of distinct key values, which is
  constant in the common case, while detail is O(N).
- Detail must remain reachable without new vocabulary, and its bytes must not
  move for a caller that opts out.
- `ssh_sessions` already chose the name `summary`; reusing it avoids two
  spellings of one idea.

## Considered Options

### A. `summary` boolean, default true, grouped counts on all five tools

Every tool gains `summary: Option<bool>` with a schemars default of `true`;
`ssh_sessions` keeps its field and flips the default. The default reply is a
total plus counts by the useful keys of each tool (agent, host and health;
status; scheme and state; baud rate and label; device family). The structured
twin keeps the entry array empty, keeps `count`, `total` and `summary: true`,
and adds a `counts` object. `summary=false` renders today's reply unchanged.

### B. A new `detailed` parameter, default false, replacing `summary`

`detailed: bool` default `false` on all five; `ssh_sessions.summary` is
removed in the same change. Detail is requested with `detailed=true`. The
name states the mode directly and reads well beside a default of `false`.

### C. `detailed` added, `summary` kept and deprecated

`detailed: bool` default `false` is added everywhere, `ssh_sessions.summary`
stays and is documented as deprecated in favour of `detailed`. Both spellings
exist during a deprecation window and `summary` is removed at the next major.

### D. Total-only summaries

`summary: bool` default true, but the summary is a bare total with no
grouping, as `ssh_sessions` shipped in ADR 0022.

## Decision Outcome

Chosen option: "Option A", because it reuses the name and meaning
`ssh_sessions` already publishes, keeps one spelling per idea, and gives the
orchestrator the shape of the inventory instead of a bare number. The owner
accepted it on 2026-12-09 and settled the decision points:

- `summary` is a boolean `Option<bool>` on all five argument structs with a
  `true` default; the detail path is `summary=false` and is byte-identical to
  v7.3.0.
- The summary is grouped, not total-only: sessions by agent, host and health;
  commands by status; subscriptions by scheme and state; open serial ports by
  baud rate and label; visible serial devices by path family. Empty key
  values group under `(none)` and `(unlabelled)`; closed enums always render
  every value, zero included; keys sort deterministically.
- Counts are taken over the full filtered set before `max_items` truncation,
  so the summary never under-reports because of a cap.
- The structured twin keeps the entry array empty, keeps `count` at `0`, keeps
  `total`, adds `counts` and serializes `summary: true` only when true.
- Every descriptor states the default, the `summary=false` escape, when
  details are worth it and the cost difference; the field doc comment says
  the same.

### Breaking-change impact

- A consumer that omits `summary` and reads entry lines or the entry array
  now gets an empty array and a `counts` object. It keeps working only if it
  already tolerates an empty list; otherwise it must pass `summary=false`.
- `docs/TOOL_CATALOG.md`, `docs/tool-catalog.json` and the input schemas
  change for all five tools.
- No tool name, resource URI, error code, notification method or environment
  variable changes; `initialize` is untouched.
- The version consequence is a major bump (`8.0.0`) because a default reply
  changes on the frozen surface. `Cargo.toml` is edited by the release
  change, not by this feature.

### Consequences

- Good: the default reply is bounded by groups instead of entries, and the
  common single-agent, single-status, single-scheme case is constant size.
- Good: the detail reply stays byte-identical, so opt-out needs no new
  vocabulary.
- Good: one spelling (`summary`) across five tools.
- Bad: it is a breaking default on five tools at once; the migration note and
  the major bump are mandatory.
- Bad: open grouping keys (host, agent, label) are still at most one group per
  entry, so the bound holds per distinct value, not per call.
- Bad: `ssh_sessions` still probes by default, so the default latency stays
  O(N) even though the bytes do not; `probe=false` is the escape.

## Pros and Cons of the Options

- **A** — pros: reuses the published name, one spelling, bounded default,
  detail unchanged. Cons: breaking default on five tools, migration required.
- **B** — pros: the name states the mode; no overloaded meaning. Cons: breaks
  the v7.3.0 `summary` spelling in the same release that flips it, and
  consumers must learn a second name.
- **C** — pros: no rename break. Cons: two spellings for one idea, a
  deprecation window and a second removal release; the pair must be kept
  consistent in five schemas and descriptions.
- **D** — pros: smallest and simplest reply. Cons: no shape of the inventory;
  a caller that needs the breakdown falls back to O(N) detail.

## More Information

Related: P-04, P-05, D-11, D-12, ADR 0022. Supersedes the ADR 0022 summary
shape and its "no per-agent breakdown in v1" decision. Sites:
`src/infra/mcp/args/connection.rs`, `src/infra/mcp/args/execute.rs`,
`src/infra/mcp/args/sub_list_args.rs`,
`src/infra/mcp/args/serial_list_ports_args.rs`,
`src/infra/mcp/args/serial_list_open_args.rs`,
`src/infra/mcp/tool_router.rs`, `src/infra/mcp/render/connection.rs`,
`src/infra/mcp/render/execute.rs`, `src/infra/mcp/render/subscription.rs`,
`src/infra/mcp/render/serial.rs`.
