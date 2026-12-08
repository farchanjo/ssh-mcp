---
status: accepted
date: 2026-12-08
deciders: [Fabricio Archanjo]
consulted: []
informed: []
---

# Rename production names without touching the wire

## Context and Problem Statement

`name.hard-to-describe` reports 1,279 names (about 367 production, 912 tests).
The detector flags long or underscore-heavy identifiers; the fix is a shorter
name that keeps the meaning. Some names reach the frozen MCP wire; some are
port surface, where a rename ripples across layers. A blind sweep would break
clients and create abbreviations that trip `no-abbreviation`.

This ADR records the policy for the production half (slice 017); test names
follow in 018.

## Decision Drivers

- P-04/P-05: tool names, argument names, response keys, resource URIs and
  serde fields are frozen.
- P-08: a port-surface rename is an ADR before the code.
- D-05: a name is easy to say and to spell; a shorter name keeps the behavior.
- `no-abbreviation` and `name.vague` constrain the replacement.
- D-12: 367 production names are one sitting; 912 tests are not.
- A rename must requalify every Gherkin and spec citation.

## Considered Options

- **Option A — census, then rename only non-wire production names; wire names
  and compound functions are residuals.**
- **Option B — rename everything, including the wire.** Breaks P-04.
- **Option C — rename only private bindings.** Half the findings stay.
- **Option D — suppress the rule.** The recurrence stays.

## Decision Outcome

Chosen option: **Option A**.

Accepted under the program delegation of ADR 0015.

- The census records kind, wire reach and decision per name.
- A non-wire name is renamed; every reference is updated in the same commit.
- A wire name (tool, argument, response key, serde field) stays as a residual
  with the wire reason.
- A name long because the function is compound is split only when the split
  is a clear win; otherwise it is renamed or residual.
- A new name must not be an abbreviation (`no-abbreviation`) or a vague word
  (`name.vague`).
- A renamed test requalifies its citation; full `speckit verify` is 0/0
  before land.
- Public Rust item renames are allowed; the binary is the only consumer.

### Consequences

- Good: the production surface reads shorter without a client break.
- Good: the wire residual list is explicit.
- Good: citations stay bound because the rename includes them.
- Bad: a port rename ripples across implementors and tests; the compiler names
  the sites.
- Bad: a compound function may stay long; the split is a separate decision.
- Bad: test names that call a renamed item change even though slice 018 owns
  test names.

### Confirmation

`make gates` green; `make dev && make tools-export-check` no diff; full
`speckit verify` 0 failed and 0 unbound; the production finding count falls by
the renames with the residuals recorded; no suppression.

## Pros and Cons of the Options

- **A** — pros: safe, reviewable, keeps the wire. Cons: residuals stay.
- **B** — pros: full sweep. Cons: breaks P-04.
- **C** — pros: smallest diff. Cons: half the findings stay.
- **D** — pros: no churn. Cons: recurrence stays.

## More Information

Related: P-04, P-05, P-08, D-05, D-12, ADR 0015, ADR 0013. Program entry F-05
in `doc/arch/quality/code-quality-roadmap.md`. Slice 018 takes the test
names.

### Amendment 2026-12-08 (measured census)

The wire definition also covers **MCP prompt names and their `prompts/list`
literals**: `investigate_session`, `upload_and_verify`,
`interactive_shell_drive`, `run_one_shot_command`,
`push_first_long_command` and the rest never change in prose. A review caught
one restored after a rename.

Port-surface renames (ADR 0013-style, accepted under the same delegation):

- `ConfigPort`: the `*_limit`, `*_cap` and `*_bytes` methods take the short
  form recorded in the census.
- `ProducerForwarder`: `forward_tail_bytes`, `forward_truncation`,
  `forward_lane_gc`.
- `SubscriberRegistry`: `record_tail_bytes`, `advance_peer_cursor`, `gc_closed_peers` -> `sweep_peers`.
- Repositories: `insert_under_cap`, `count_running`, `count_active`.

Convention: a resolver that returns a bare integer carries its unit suffix
(`_secs`, `_ms`); the `resolve_` prefix goes.

Permanent residuals (2): `ssh_shell_wait_for` is a tool name;
`supported_protocol_versions` is the rmcp `ServerHandler` method. The private
free fn became `protocol_versions`.

Deviations recorded in the census: `stat_local_zero` -> `stat_local_optional`
and `shell_initial_json` -> `shell_initial_structured` (the first-choice names
still hit the detector); `serial_*_render`, `collect_transfer_resources`,
`build_use_cases_inner` and the four `detail_for_*` are restored old names and
stay flagged residuals.

## Open Decisions

None. The census settles each name; the wire residual rule is fixed.
