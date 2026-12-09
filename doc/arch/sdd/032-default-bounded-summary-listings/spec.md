---
id: 01a25991-841a-76d0-9801-4bc4c8c3c4a7
number: 032
slug: default-bounded-summary-listings
status: implemented
created_at: 2026-12-09T06:50:38.490974182Z
---
# Feature Specification: Default Bounded Summary Listings

Feature: 032-default-bounded-summary-listings
Created: 2026-12-09

Five listing tools answer with a full per-entry listing on every call:
`ssh_sessions` (`src/infra/mcp/tool_router.rs:1673`), `ssh_commands`
(`:1846`), `sub_list` (`:2560`), `serial_scan` (`:2672`) and `serial_active`
(`:2685`). Each entry is rendered twice, as a text line and as a structured
JSON object, so a caller that only needs the shape of the inventory pays O(N)
bytes and tokens for entries it never reads. `ssh_sessions` already has a
`summary` boolean added in v7.3.0 (`SshSessionsArgs`, commit b5690b5); it
defaults to `false` (`src/infra/mcp/args/connection.rs:66-68`,
`src/infra/mcp/tool_router.rs:2780`).

This feature makes a bounded, grouped summary the default reply of all five
tools. The control is one boolean, `summary`, on every one of them, default
`true`. Per-entry details are returned only when the caller passes
`summary=false` explicitly. For `ssh_sessions` the existing parameter keeps its
name, meaning and structured key and only its default flips.

The wire is a frozen contract (P-04) and additions are opt-in (P-05); a
default flip is therefore a breaking change and is decided in ADR 0023 before
any code. The version consequence is a major bump; `Cargo.toml` is not edited
by this feature.

## Why

- An orchestrator that fans out over dozens of sessions, commands, lanes or
  serial ports usually needs the counts, not the entries.
- Entries are emitted twice (text and structured twin), so their cost is paid
  on both channels.
- The summary is bounded by the number of distinct key values, not by the
  entry payload; it is constant for the common case (one agent, one status,
  one scheme, one baud rate).
- Detail remains one explicit argument away, and its shape does not change.

## Behavior after the feature

1. `summary: bool` exists on all five argument structs with
   `#[schemars(default = "...")]` returning `true`. `false` renders today's
   detail reply byte-for-byte. `ssh_sessions` keeps its `summary` field and
   `default_summary` helper; its default flips to `true`.
2. Under `summary=true` (the default) each tool emits a total plus one
   `BY_<KEY>:` line per grouping key, with counts sorted deterministically
   (`ssh_sessions`: agent, host, health; `ssh_commands`: status; `sub_list`:
   scheme, state; `serial_active`: baud rate, label; `serial_scan`: device
   family). Exact keys and the text block are fixed per FR-002 to FR-006.
3. The structured twin under `summary=true` keeps the existing entry array
   empty (`sessions`, `commands`, `subs`, `ports`, `paths`), keeps `count` at
   `0`, keeps `total` at the full filtered count, adds a `counts` object and
   sets `summary: true`. The key is serialized only when true.
4. Counts are computed over the full filtered set, before any `max_items`
   truncation, so a summary never under-reports because of a cap.
5. Every one of the five tool descriptions states that summary is the default,
   that details require `summary=false`, when to ask for details and the cost
   difference; the `summary` field doc comment says the same.
6. `docs/API.md`, `docs/MIGRATION.md`, `CHANGELOG.md` and the regenerated
   tool catalogue carry the change; the Python suites that assert the old
   default pass `summary=false`.
7. ADR 0023 records the decision, the breaking-change impact, the major bump
   consequence and the rejected alternatives: a new `detailed` parameter
   replacing `summary`, `detailed` plus a deprecated `summary`, and
   total-only summaries.

## User Stories

- As an orchestrator, I want the default listing to be a bounded count, so
  that discovery costs tokens proportional to the number of groups, not to
  the number of entries.
- As a debugging caller, I want `summary=false` to return the full listing in
  today's shape, so that the detail path needs no new vocabulary.
- As an MCP host author, I want the tool description to tell me when details
  are worth the cost, so that I do not page through entries by default.

## Out of Scope

- A new tool, or a second parameter that selects the detail mode.
- Cursor paging, offset paging or a `max_items` default change.
- Removing or renaming any existing key, argument, render line or error code.
- Changing `probe`, `max_items`, `uri_prefix`, `peer_id`, `session_id` or
  `status` semantics.
- Probe concurrency or making `summary=true` imply `probe=false`.

## Functional Requirements

### FR-001 `summary` defaults to true on all five tools

`SshSessionsArgs`, `SshCommandsArgs`, `SubListArgs`, `SerialListPortsArgs`
and `SerialListOpenArgs` each carry `summary: Option<bool>` with a schemars
default of `true`. Omitting the argument renders the summary; `summary=false`
renders today's detail reply unchanged. The two serial argument structs stop
being empty, and their `empty_structs_with_brackets` allowance is re-checked.

**Acceptance.**
The input schema of each of the five tools declares `summary` with default
`true`; a call without the argument renders the summary and a call with
`summary=false` renders the old detail bytes.

### FR-002 `ssh_sessions` summary shape

Under `summary=true` the text block is `SSH_SESSIONS: OK`, `TOTAL: <n>`,
`BY_AGENT: <agent>=<n> ...`, `BY_HOST: <host>=<n> ...`,
`BY_HEALTH: healthy=<n> unhealthy=<n> unknown=<n>`, then the existing
`WARN: SUB_LEAK_RISK` lines, then `NEXT:`. Sessions without an agent group
under `(none)`. Health renders `unknown` when the probe was skipped
(`probe=false`). The structured twin is the section Behavior item 3 with
`counts: {by_agent, by_host, by_health}`.

**Acceptance.**
At N=100 the summary text stays under 500 bytes and the structured `counts`
sums to `total`; an empty repository renders `TOTAL: 0`.

### FR-003 `ssh_commands` summary shape

Under `summary=true` the text block is `SSH_COMMANDS: OK`, `TOTAL: <n>`,
`BY_STATUS: running=<n> completed=<n> cancelled=<n> failed=<n>`, then the
existing WARN lines, then `NEXT:`. The structured twin is section Behavior
item 3 with `counts: {by_status}`.

**Acceptance.**
`BY_STATUS` always names all four statuses (zero included) so the block keeps
a stable shape; `counts.by_status` sums to `total`.

### FR-004 `sub_list` summary shape

Under `summary=true` the text block is `SUB_LIST: OK`, `SUBS_TOTAL: <n>`,
`BY_SCHEME: <scheme>=<n> ...`, `BY_STATE: active=<n> paused=<n>`, then
`NEXT:`. Schemes are the resource schemes already carried by `SubSummary.kind`
(`shell`, `command`, `transfer`, `session`, `forward`, `serial`, `rsync`).
The structured twin is section Behavior item 3 with `counts: {by_scheme,
by_state}`.

**Acceptance.**
`BY_STATE` always names both states; `counts.by_scheme` sums to `total`; a
`uri_prefix` filter narrows the counted set.

### FR-005 `serial_active` summary shape

Under `summary=true` the text block is `SERIAL_ACTIVE: OK`, `TOTAL: <n>`,
`BY_BAUD: <baud>=<n> ...`, `BY_LABEL: <label>=<n> ...`, then `NEXT:` when
non-empty. Unlabelled ports group under `(unlabelled)`. The structured twin
is section Behavior item 3 with `counts: {by_baud, by_label}`.

**Acceptance.**
`BY_BAUD` is sorted numerically ascending; `counts.by_baud` sums to `total`.

### FR-006 `serial_scan` summary shape

Under `summary=true` the text block is `SERIAL_SCAN: OK`, `TOTAL: <n>`,
`BY_DEVICE: <family>=<n> ...`, then `NEXT:` when non-empty. The family is
derived from the path: `ttyUSB`, `ttyACM`, `ttyS`, `cu`, `COM` (a `COM<n>`
name) or `other`. On macOS, `/dev/tty.*` dial-in names (for example
`/dev/tty.usbserial-*` and `/dev/tty.usbmodem*`) are the twin of `/dev/cu.*`
and count in the `cu` family; the family set stays six. The structured twin
is section Behavior item 3 with `counts: {by_device}`.

**Acceptance.**
Every visible path falls in exactly one family; `counts.by_device` sums to
`total`; a path outside the known families counts as `other`.

### FR-007 Description and parameter documentation

Each of the five tool descriptions states: summary is the default; details
require `summary=false`; ask for details when entry identity or per-entry
fields are needed; the summary is bounded and the detail reply is O(N). Each
`summary` field doc comment states the default and the same trade-off.

**Acceptance.**
A source-level assertion per tool finds the default, the `summary=false`
escape and the cost sentence in the descriptor; `make tools-export-check`
reflects the new descriptions.

### FR-008 Documentation, catalogue and Python suites

`docs/API.md` documents `summary` on all five tools, `docs/MIGRATION.md` gains
the breaking-change entry with the `summary=false` recipe, `CHANGELOG.md`
records it, the tool catalogue and `docs/tool-catalog.json` are regenerated,
and every Python case that asserts the old default passes `summary=false`
while new cases cover the default summary and the explicit detail call.

**Acceptance.**
`docs/API.md`, `docs/MIGRATION.md`, `CHANGELOG.md` and the catalogue carry the
argument; the updated and new Python cases pass.

### FR-009 Gate

`make gates`, a full `speckit verify` and `speckit validate` are green; the
snapshot suites `tests/v4_smoke.rs`..`tests/v7_rsync_smoke.rs` stay green; no
lint is silenced.

**Acceptance.**
Every command green with no new allowance.

## Security Requirements

- **Data sensitivity/classification.** No new data is read. The summary
  exposes host, agent id, session health, command status, subscription scheme
  and state, serial path, baud rate and label — all already present in the
  detail reply, only aggregated. The summary exposes strictly fewer bytes.
- **Authentication/authorization.** Not applicable — the five tools already
  sit behind the existing transport surface, and `summary` adds no
  authenticated path, credential or permission boundary.
- **Input validation.** The only new input is a JSON boolean through serde,
  which rejects a non-boolean type; no free-form parsing is added. An
  interaction with `max_items` cannot overflow because counts are taken over
  the filtered set with `usize`.
- **Cryptography in transit/at rest.** Not applicable — the feature moves no
  data that was not already on the wire and persists nothing.
- **Logging/audit.** No new log line, metric or span. Existing WARN
  (`SUB_LEAK_RISK`) and `NEXT:` lines are preserved under summary.
- **Error-handling information exposure.** No new error code or path. The
  existing `STORAGE_ERROR`/`SERIAL_ERROR` wording is unchanged, and a
  summary reply renders the same `TOOL_NAME: ERROR` three-line shape on
  failure.

## Acceptance Scenarios

Given a caller that omits `summary` on any of the five tools
When  the call runs
Then  the reply is the grouped summary and carries no entry lines (FR-001).

Given a caller that passes `summary=false`
When  the call runs
Then  the reply is byte-identical to the v7.3.0 detail reply (FR-001).

Given 100 sessions with two agents, three hosts and mixed health
When  `ssh_sessions` runs without arguments
Then  the reply is under 500 bytes and `counts` sums to `total` (FR-002).

Given commands in all four statuses
When  `ssh_commands` runs without arguments
Then  `BY_STATUS` names all four statuses and sums to `total` (FR-003).

Given paused and active lanes across two schemes
When  `sub_list` runs without arguments
Then  `BY_STATE` names both states and `counts.by_scheme` sums to `total`
(FR-004).

Given labelled and unlabelled open ports at two baud rates
When  `serial_active` runs without arguments
Then  unlabelled ports count under `(unlabelled)` and `counts.by_baud` sums
to `total` (FR-005).

Given visible devices from several families
When  `serial_scan` runs without arguments
Then  every path falls in exactly one family and unknown paths count as
`other` (FR-006).

## Edge Cases

- Empty repository: `TOTAL: 0`, every key line present with zero counts, the
  existing empty `NEXT:` line.
- `max_items` smaller than the set: `total` and the counts describe the full
  filtered set, not the truncated slice.
- `probe=false`: health counts `unknown` for every session and no dead-session
  purge runs.
- `ssh_sessions` leak alerts: `WARN:` lines render under summary exactly as
  under detail.
- `serial_active` with a duplicate label: the label groups into one count.
- `serial_scan` path with an unknown prefix: counts as `other`.
- `summary=false` combined with any filter or cap: today's reply, unchanged.

## Observability

No metric, span or log line is added or removed. The summary reuses the
existing text envelope and the existing `WARN:` tail; operators keep reading
the same `TOOL: OK` blocks.

## Clarifications

Answered on 2026-12-09.

### Q-1 `serial_scan` device family

Use the closed path-family set `ttyUSB`, `ttyACM`, `ttyS`, `cu`, `COM` and
`other`. The parent directory is not a useful group (`/dev` collapses every
Linux device into one), while the device prefix separates the real families.
On macOS, `/dev/tty.*` dial-in names are the twin of `/dev/cu.*` and count in
`cu`.

### Q-2 `serial_active` grouping key

Keep `baud_rate` plus `label`. A path is unique per open port, so grouping by
path is one group per entry; the label is the only free-form human key the
entry carries, and unlabelled ports group under `(unlabelled)`.

### Q-3 Structured twin under summary

Keep the entry array empty and add `counts`. A consumer that reads
`sessions`/`commands`/`subs`/`ports`/`paths` as a list keeps its type; only
the content becomes empty, and `summary: true` plus `counts` make the mode
explicit.

### Q-4 Probe interaction

Keep `summary` and `probe` independent. `summary=true` still probes unless
`probe=false`, because the health grouping needs the probe; the cheapest call
is `summary=true, probe=false`.
