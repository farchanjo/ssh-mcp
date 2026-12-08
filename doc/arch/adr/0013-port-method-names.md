---
status: accepted
date: 2026-12-07
deciders: [Fabricio Archanjo]
consulted: []
informed: []
---

# Port method names in noun form and the rmcp exception

## Context and Problem Statement

`calisthenics-code.getter-setter` reports 36 methods named `get_*` or `set_*`
(23 production, 13 test). Three of them are port surface:

- `RsyncSftpFsPort::set_metadata` (`src/ports/rsync_sftp_fs.rs:165`);
- `SubscriberLanePort::set_filter` (`src/ports/subscriber_lane.rs:140`) and
  the same name on `LocalSubscriberLaneAsync` (`:230`);
- `SubscriberLanePort::set_inline_push` (`src/ports/subscriber_lane.rs:166`).

Review note 2026-12-08: the 0014 move relocated the traits — `metadata` is
`src/ports/rsync_sftp_fs.rs:117`, `filter` is `src/ports/lane_admin.rs:57`
and `src/ports/local_subscriber_lane_async.rs:64`, `inline_push` is
`src/ports/lane_admin.rs:83`. The decision is unchanged.

Two more are rmcp trait methods and cannot be renamed without breaking the
`ServerHandler` impl: `get_info` (`src/infra/mcp/tool_router.rs:4234`) and
`get_prompt` (`:4350`). The rest are first-party inherent methods, fakes and
test names: `get_or_mint`, `get_with_fingerprint`, `get_file`, `get_meta`,
`set_connect_gate`, `set_healthy`, `set_last_health_check`, `set_relay`,
`set_shell`, `set_command`, `set_tail`,
`command_output_render`, `command_output_structured`, and the
`set_filter_*` test functions.

Supersession (2026-12-08): ADR 0018 replaces `set_healthy` and
`set_last_health_check` with one `health_probe(at, healthy)` in
`src/domain/session.rs`; those two entries are no longer renamed as written.
The rest of the list stands.

A port rename changes port surface, so P-08 requires the decision before the
code. No wire artifact changes: the methods are Rust API, not MCP arguments.

## Decision Drivers

- D-05: a method name is a noun; `get_`/`set_` add a word without meaning.
- P-01: every port is a pure trait with one composition-root binding; a rename
  must update every implementor, fake and call site in one change.
- P-08: a port-surface change is an ADR before the code.
- P-09: names are en-US and descriptive.
- The rmcp trait names are fixed by an external crate; an exception must be
  written down, not rediscovered per review.
- D-12: the rename is mechanical and reference-driven, so it stays reviewable.

## Considered Options

- **Option A — rename every first-party `get_*`/`set_*` method to a noun,
  except methods required by an external trait.** The three port methods
  become nouns; the fakes and call sites follow; `get_info` and `get_prompt`
  stay and are recorded as permanent exceptions.
- **Option B — rename only the three port methods.** Smallest port diff. The
  other 33 findings stay, so the rule does not reach zero.
- **Option C — keep the names and add a `[constitution] suppress` entry.**
  The rule is demoted to `info` on the paths. A suppression leaves the
  finding in place, so the recurrence item keeps firing.
- **Option D — rename `set_*` only.** `set_` is the clearer smell; `get_` is
  conventional. Half the findings stay and the rule does not reach zero.

## Decision Outcome

Chosen option: **Option A**.

- Port methods: `set_metadata` -> `metadata`, `set_filter` -> `filter`,
  `set_inline_push` -> `inline_push`. Both the sync and the async trait
  surface use the same name.
- First-party inherent methods: `get_or_mint` -> `mint`, `get_with_fingerprint`
  -> `with_fingerprint`, `get_file` -> `file`, `get_meta` -> `meta`,
  `set_connect_gate` -> `connect_gate`, `set_healthy` -> `healthy`,
  `set_last_health_check` -> `last_health_check`, `set_relay` -> `relay`,
  `set_shell` -> `shell`, `set_command` -> `command`, `set_tail` -> `tail`,
  `command_output_render` -> `command_output_render`,
  `command_output_structured` -> `command_output_structured`.
- Superseded (2026-12-08) by ADR 0018: `set_healthy` -> `healthy` and
  `set_last_health_check` -> `last_health_check` become one `health_probe`;
  the session tests keep their names. The remaining renames stand.
- Test functions that name a `set_*`/`get_*` method move with it, and the
  Gherkin scenario and `spec.md` acceptance citation move in the same commit.
- Permanent exception: a method required by an external trait keeps the
  trait's name. Today that is `rmcp::ServerHandler::get_info` and
  `get_prompt`. The exception is recorded here, not re-argued per review.
- A field and an accessor may share a name (`filter` field, `filter`
  method); Rust resolves them by position.
- `findReferences` runs before each rename; every implementor, fake, mock and
  call site lands in the same commit. `make check` is the compile proof.

### Consequences

- Good: the port reads as a set of nouns and the rule reaches zero.
- Good: the exception list is explicit, so a reviewer does not ask for
  `get_info` to be renamed.
- Bad: the ripple crosses `ports`, `adapters` (real and fake), `application`
  and `infra`; every site is mechanical but the diff is wide.
- Bad: `set_metadata` -> `metadata` collides in reading with a future getter;
  the port has no metadata getter today, and a future one takes `metadata_of`
  or a snapshot type.
- Bad: the test renames touch proof citations; a missed citation is caught by
  `speckit verify`, not by the compiler.
- Bad: no behavior changes, so the feature has no new production test; the
  existing suite is the proof.

### Confirmation

`make check` compiles every target with fixtures; `make gates` is green;
`speckit validate --offline` reports zero `calisthenics-code.getter-setter`
findings; the two rmcp methods are the only `get_*` left in the touched
scope and are named in the feature spec; `speckit verify` is green after the
citation moves.

## Pros and Cons of the Options

- **A** — pros: reaches zero, one rule, reference-driven. Cons: wide diff,
  external-trait exception must be maintained.
- **B** — pros: small. Cons: 33 findings stay, so the rule stays recurrent.
- **C** — pros: no code churn. Cons: the finding remains; recurrence is not
  retired.
- **D** — pros: smaller than A. Cons: `get_` findings remain, so the rule is
  not cleared.

## More Information

Related: P-01, P-08, P-09, D-05, D-12. Program entries F-07a and F-07b in
`doc/arch/quality/code-quality-roadmap.md`. The port sites are
`src/ports/rsync_sftp_fs.rs:165` and `src/ports/subscriber_lane.rs:140`,
`:166`, `:230`; the rmcp methods are `src/infra/mcp/tool_router.rs:4234` and
`:4350`.

## Open Decisions

- Are `metadata`, `filter` and `inline_push` the accepted nouns, or does the
  owner prefer `apply_metadata`, `replace_filter` and `enable_inline_push`?
- Does the exception cover only external trait methods, or also a
  conventional `get_` the owner wants to keep?
- Do test function names move too, or stay as they are (13 findings)?

## Acceptance

Accepted by the owner on 2026-12-07.

Reviewed: 2026-12-08

Review note: re-read against master; ADR 0018 supersedes the two session-setter entries through health_probe, the rest stands.
