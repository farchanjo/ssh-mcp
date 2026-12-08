---
status: accepted
date: 2026-12-07
deciders: [Fabricio Archanjo]
consulted: []
informed: []
---

# Decompose the use-case container

## Context and Problem Statement

`UseCases` (`src/composition/mod.rs:97`) is one struct with 19 type
parameters and 37 public fields, one per use case. It is passed whole to
`McpSshServer` (`src/infra/mcp/tool_router.rs:1519`), to every handler helper,
to the production builder (`src/composition/prod.rs:177`) and to the fixture
builder. D-05 keeps entities small; `speckit validate --offline` reports the
37-field type under `calisthenics-code.small-entities`, and the same rule
also flags 174 sites in total, including 92 `impl` blocks over 50 lines.

The container is the composition root's public shape. It sits in
`composition`, the leaf layer, and `infra` imports it, so a split is a
cross-layer decision under P-08. P-01 requires static dispatch and a
compile-time wiring error; `Box<dyn Trait>` is not allowed on the hot path.

## Decision Drivers

- D-05: no type carries more than seven fields; the container is five times
  over the limit.
- P-01: the use cases stay generic over their ports, the composition root
  pins one adapter per port, and a missing wiring is a compile error.
- D-08: a missing collaborator fails at compile time, not at runtime.
- D-12: the split must stay reviewable; the ripple is mechanical and must be
  enumerable.
- The `port_forward` feature gate is the only conditional field; a split must
  not duplicate the container for the two feature configurations.
- No wire artifact moves; `UseCases` is not serialized.

## Considered Options

- **Option A — grouped sub-structs.** Split by tool domain into
  `ConnectionUseCases`, `CommandUseCases`, `ShellUseCases`,
  `TransferUseCases`, `ResourceUseCases` and `SubscriptionUseCases`, each
  with its own parameters and at most seven fields. `UseCases` holds six
  fields. Handlers take the group they use.
- **Option B — private fields with accessor methods.** Keep one struct, make
  the fields private and expose `connect()`, `execute()`, and so on. The
  type keeps 37 fields; the accessor surface is large but the split is
  smaller.
- **Option C — one struct per tool.** A `ConnectTools`, `ExecTools`, … type
  built by the composition root and pinned into the server. The finest split,
  but the server grows 39 fields instead of one, and every cross-tool helper
  needs a new parameter.
- **Option D — a facade trait with `Box<dyn>`.** One trait per group, boxed
  in the server. Dynamic dispatch on every tool call. Rejected on P-01's
  static-dispatch preference and because the call path is not hot enough to
  pay for a vtable indirection when generics already work.

## Decision Outcome

Chosen option: **Option A plus B**: grouped sub-structs, private fields and
one accessor per group.

- The groups are the tool domains already documented in
  `src/infra/mcp/args/mod.rs:1-23`: connection, command, shell, transfer,
  resource and subscription. A group holds at most seven fields.
- `UseCases` holds the six groups. The `port_forward` field stays inside the
  group that owns it and stays `#[cfg(feature = "port_forward")]`.
- Fields become private; the groups and the root expose accessors. A handler
  takes the narrowest group it needs, not the root.
- The split lands in one feature (F-09a) with the mechanical sites listed by
  `findReferences`. The test fixtures build the same groups; no second
  container shape is introduced.
- `ProdUseCases` stays one alias over the root. The group types are
  parameterized, so the alias grows but the server type does not.

### Consequences

- Good: every type is under the seven-field limit and a handler sees six
  fields instead of 37.
- Good: the compile-time wiring stays; a missing adapter is still a build
  error.
- Good: the group boundary matches the argument-module boundary, so the
  review reads one domain at a time.
- Bad: the type-parameter list is now spread over six types; a new port is
  added to its group and the alias, not to the root. The compiler still names
  every construction site.
- Bad: accessors add a small amount of boilerplate and a name per field. The
  `getter-setter` rule flags `get_*` names, so accessors are nouns.
- Bad: the feature is high blast radius: `composition/mod.rs`,
  `composition/prod.rs`, `composition/fixtures.rs`, every `UseCases<...>`
  site under `infra/mcp/`, and the test builders move together.
- Bad: `clippy::type_complexity` may need a type alias per group; no
  `#[allow]` is added.

### Confirmation

`make check` compiles every target with fixtures and without
`port_forward`; the existing tool-router and composition tests stay green;
`speckit validate --offline` no longer reports the 37-field type and reports
zero `calisthenics-code.small-entities` findings for the container; no wire
artifact moves.

## Pros and Cons of the Options

- **A+B** — pros: meets the limit, keeps static dispatch, matches the existing
  module boundary. Cons: wide mechanical ripple, accessor boilerplate.
- **B only** — pros: smaller diff. Cons: the type still has 37 fields, so the
  finding stays and the reader still sees the whole container.
- **C** — pros: finest view. Cons: 39 server fields and a new parameter for
  every cross-tool helper; more churn than A for the same rule.
- **D** — pros: a small server type. Cons: dynamic dispatch and a vtable on
  every call; P-01 already prefers generics.

## More Information

Related: P-01, P-08, D-05, D-08, D-12. Program entry F-09a in
`doc/arch/quality/code-quality-roadmap.md`. The argument-module split is
`src/infra/mcp/args/mod.rs:1-23`; the container is
`src/composition/mod.rs:97-176`.

## Open Decisions

- Are the six group names the ones the owner wants, or should they follow the
  module names exactly (`connection`, `execute`, `shell`, `sftp`, `resource`,
  `subscription`)?
- Do handlers take a group, or keep the root behind accessors?
- Does the `port_forward` field keep its `#[cfg]` inside `ConnectionUseCases`,
  or does the group itself become feature-gated?

## Acceptance

Accepted by the owner on 2026-12-07.

Reviewed: 2026-12-08

Review note: re-read against master; the UseCases split is still roadmap F-08, the grouping and accessor decision stands.
