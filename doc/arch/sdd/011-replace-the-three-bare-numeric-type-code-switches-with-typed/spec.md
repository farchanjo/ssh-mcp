---
id: 01a25367-a9ec-704c-81c0-4ce2a51c01aa
number: 011
slug: replace-the-three-bare-numeric-type-code-switches-with-typed
status: implemented
created_at: 2026-12-08T02:07:12.36425992Z
---
# Feature Specification: Replace The Three Bare Numeric Type Code Switches With Typed

Feature: 011-replace-the-three-bare-numeric-type-code-switches-with-typed
Created: 2026-12-08

Three decoders switch over a bare `u8`: the lifecycle state tag
(`src/domain/lifecycle.rs:83`, arms `0..=3`), the rsync mplex wire tag
(`src/adapters/rsync/wire/io.rs:132`, eighteen literal arms plus `Unknown`),
and the serial data-bits decoder (`src/adapters/serial/state.rs:538`, arms
`5..=8`). Each is a Type Code: a new variant is a new literal arm that the
compiler does not check, and a missed arm silently changes the mapping.
`speckit validate --offline` reports all three as `switch.type-code`, one of
the five recurrence items, firing in 48 of the last 50 runs.

The first feature of the code-quality program
(`doc/arch/quality/code-quality-roadmap.md`, F-01) retires the rule. It is a
refactor: the encoded bytes, the decoded values, the error variants and the
rendered text do not move.

## Why

- The lifecycle tag is the `AtomicU8` encoding shared by `domain` and
  `adapters/lifecycle/`. A fifth state today means a new arm in `from_u8` and
  a new discriminant in `as_u8`, with no compiler link between them.
- The mplex tag table is a wire contract: the biased byte is `tag + 7` per
  `rsync.h`. A typo in one arm corrupts one frame class; the table makes the
  byte the variant's discriminant and the round trip a test.
- The serial data-bits decoder accepts `5..=8`; an out-of-range value is a
  typed `SerialOpenError::InvalidDataBits`. A local enum gives the accepted
  set a name and a `TryFrom`.
- The rule is recurrent; the program retires it first so the red window
  shortens. Later features may not reintroduce the pattern.

## Behavior after the feature

1. `LifecycleState` is `#[repr(u8)]` with the canonical tags as explicit
   discriminants (`Owned = 0`, `Observed = 1`, `Releasing = 2`,
   `Closed = 3`). The discriminant is the single declaration of the code;
   `as_u8` is an exhaustive match over `self` and `from_u8` decodes through a
   `[LifecycleState; 4]` table, returning `None` for any other byte. Their
   agreement is pinned by tests that cast each variant in test code.
2. `MplexTag` is `#[repr(u8)]` with the biased wire byte as the discriminant
   of every fieldless variant. The discriminant is the single declaration of
   the code; `to_wire` is an exhaustive match over `self` and `from_wire`
   decodes through a `[Option<MplexTag>; 110]` table, preserving an unknown
   byte as `Unknown(byte)`.
3. `SerialDataBits` is a local `#[repr(u8)]` enum (`Five = 5` … `Eight = 8`)
   with `TryFrom<u8>` and `into_tokio`. `SerialConfig::data_bits` stays `u8`;
   `open_native_stream` converts through `TryFrom` and maps a failure to
   `SerialOpenError::InvalidDataBits(config.data_bits)`. The private
   `into_tokio_data_bits` helper is removed.
4. No byte, value, error variant, error message or rendered line changes.
   Every existing test in the three modules stays green unchanged, except the
   data-bits test that names the removed helper.
5. `speckit validate --offline` reports zero `switch.type-code` findings and
   stays at zero for two consecutive runs. No other rule regresses.

## Invariants

- **I-1** `LifecycleState::from_u8(state.as_u8()) == Some(state)` for every
  variant; `from_u8` rejects `4` and `255`.
- **I-2** `MplexTag::from_wire(tag.to_wire()) == tag` for every known tag;
  an unknown byte `b` round-trips as `Unknown(b)`.
- **I-3** `SerialDataBits::try_from(5..=8)` succeeds and maps to the matching
  `tokio_serial::DataBits`; every other byte is `Err`.
- **I-4** The wire bytes are the ones pinned by
  `tag_wire_bytes_match_rsync_h` and the serial defaults stay 8N1.
- **I-5** No `#[allow]`, no `#[expect]`, no waiver and no configuration key
  changes.
- **I-6** The lifecycle encoding stays `Copy`, `Eq` and `Hash`; the serial
  enum stays `Copy`; no allocation is added to a hot path.

## User Stories

- As a maintainer, I want a new lifecycle state or mplex tag to be one enum
  variant, so that the compiler names every mapping that must change.
- As a reviewer, I want the wire byte to be the variant's discriminant, so
  that a wrong byte is visible where the variant is declared.
- As a maintainer, I want the serial data-bits set to be a type, so that the
  accepted values and their `tokio_serial` mapping live together.
- As the owner, I want the first recurrence item retired, so that the
  program's gate starts from a smaller red baseline.

## Out of Scope

- Wrapping the remaining primitives (`data_bits: u8` stays a `u8`;
  `SerialConfig` is F-10f's).
- Renaming the three decoders (`from_u8`, `from_wire` stay; F-07 covers
  method names).
- Moving the enums to new files (F-06 covers one type per file).
- Any MCP argument, result, tool description or resource URI.
- The rsync protocol version floor and the serial defaults.

## Functional Requirements

### FR-001 The lifecycle state tag is an enum discriminant

`LifecycleState` carries `#[repr(u8)]` and explicit discriminants `0..=3`.
The discriminant is the single declaration of the code; `as_u8` is an
exhaustive match over `self` returning the tag, and `from_u8` indexes a
`STATES` table and returns `None` outside it. `from_u8` is not `const`:
`slice::get` and `usize::from` are not const-stable on the pinned 1.99.1
toolchain, and no const caller exists. Serde keeps its `snake_case` string
representation; the `AtomicU8` encoding is unchanged.

**Acceptance.**
`crate::domain::lifecycle::tests::state_from_u8_round_trips`,
`...::state_from_u8_rejects_unknown_tag` and
`...::state_encodes_to_distinct_u8_tags` stay green.
`crate::domain::lifecycle::tests::discriminants_match_as_u8` casts each
variant (`state as u8`) in test code and asserts the match and the
discriminant agree.

### FR-002 The mplex wire tag is an enum discriminant

Every fieldless `MplexTag` variant carries its biased wire byte as the
discriminant (`Data = 7` … `NoSend = 109`). The discriminant is the single
declaration of the code; `to_wire` is an exhaustive match over `self`
returning the tag, or the preserved byte for `Unknown`. `from_wire` indexes a
`const` table of literal length 110 and falls back to `Unknown(byte)`.
`from_wire` is not `const` for the same reason as `from_u8`; no const caller
exists. The `is_fatal` and `is_advisory` predicates and the frame dispatch
keep their current arms.

**Acceptance.**
`crate::adapters::rsync::wire::io::tests::tag_wire_bytes_match_rsync_h`,
`...::tag_roundtrip_known_values`, `...::tag_unknown_preserves_byte`,
`...::fatal_predicate_matches_only_known_fatal` and
`...::advisory_predicate_matches_only_log_levels` stay green.
`...::wire_table_round_trips_every_known_tag` casts each variant
(`tag as u8`) in test code, asserts the match and the discriminant agree,
asserts `WIRE_TAG_TABLE_LEN - 1 == usize::from(MplexTag::NoSend.to_wire())`,
counts the 18 `Some` slots, and asserts the gaps decode to `Unknown`.

### FR-003 Serial data bits are a typed decoder

`SerialDataBits` names the four accepted widths and implements `TryFrom<u8>`
and `into_tokio`. `open_native_stream` uses `TryFrom` and keeps the
`SerialOpenError::InvalidDataBits` mapping and its message. The helper
`into_tokio_data_bits` is removed.

**Acceptance.**
`crate::adapters::serial::state::tests::data_bits_outside_5_to_8_is_rejected`
is updated to `SerialDataBits::try_from` and stays green;
`...::config_new_sets_8n1_defaults` stays green;
`...::data_bits_try_from_maps_every_accepted_width` asserts the four
successes and their `tokio_serial` values.

### FR-004 No behavior or wire change

The three modules keep every other test green. The rsync snapshot suite, the
serial parsing tests and the exported tool catalogue are unchanged. No error
variant, message, status line or default moves.

**Acceptance.**
`tests/v7_rsync_smoke.rs::transport_auto_routes_to_wire_when_rsync_v31_present`
and `...::transport_auto_routes_to_sftp_when_rsync_missing` stay green;
`make tools-export-check` exits 0 with no diff.

### FR-005 The recurrence item retires

`make gates` is green in the dev profile. `speckit validate --offline`
reports zero `switch.type-code` findings, twice consecutively, and no other
rule count rises. `speckit missing --offline` drops the item after the
50-run window rolls past the last firing run.

**Acceptance.**
`cargo fmt --all -- --check`, `cargo check --all-features --all-targets`,
`cargo clippy --all-features -- -D warnings`,
`cargo nextest run --lib` and
`cargo nextest run --tests --features test-fixtures` exit 0;
`speckit validate --offline` exits 0 with the rule at zero.

## Security Requirements

- **Data sensitivity/classification.** No new data class. The lifecycle tag
  is internal state, the mplex tag is protocol metadata and the data-bits
  value is configuration; none is secret.
- **Authentication/authorization.** No new surface. The three decoders sit
  behind the existing session, rsync and serial paths.
- **Input validation.** The wire byte and the data-bits byte are the only
  untrusted inputs. `from_wire` keeps a total function (unknown bytes
  preserved) and `TryFrom` keeps the `5..=8` bound and the typed error. A
  malformed frame cannot panic: the table lookup is bounded and the fallback
  is `Unknown`.
- **Cryptography in transit/at rest.** Untouched. The mplex tag is framing
  inside the already-encrypted SSH channel; no key material moves.
- **Logging/audit.** The unknown-tag log path keeps the preserved byte, so a
  new peer tag is still diagnosable. No value here is sensitive.
- **Error-handling information exposure.** `InvalidDataBits` keeps the byte
  and its message. `Unknown(byte)` keeps the byte. Neither adds session or
  credential detail.

## Acceptance Scenarios

Given the four `LifecycleState` variants
When  `as_u8` and `from_u8` run over them
Then  the tags are `0..=3`, every tag round-trips and `4`/`255` are `None`
      (FR-001).

Given every known `MplexTag` variant and an unknown byte
When  `to_wire` and `from_wire` run
Then  the known bytes are the `rsync.h` values, the unknown byte is preserved
      and every predicate keeps its arm (FR-002).

Given the bytes `5`, `6`, `7`, `8`, `4` and `9`
When  `SerialDataBits::try_from` runs
Then  the first four map to the matching `tokio_serial` value and the last
      two are `Err` (FR-003).

Given the finished tree
When  the gate and the snapshot suites run
Then  they are green and the tool catalogue is unchanged (FR-004).

Given the finished tree
When  `speckit validate --offline` runs twice
Then  `switch.type-code` is zero on both runs and no other rule rose (FR-005).

## Edge Cases

- An unknown mplex byte `0xfe` stays `Unknown(0xfe)` and `to_wire` returns
  `0xfe`; the existing test pins it.
- An mplex byte below `MPLEX_BASE` (for example `0`) is `Unknown(0)`; the
  table is indexed by the raw byte and its first seven entries are `None`.
- A data-bits byte of `0` or `255` is `Err`, not a panic; the existing test
  covers both ends.
- A lifecycle byte of `4` is `None`; the refcount adapter already treats
  `None` as `Closed`.
- The serial default stays `8`; a missing argument still reaches
  `default_data_bits`.

## Observability

No metric, span or log line is added. The three decoders are pure and
synchronous. The unknown-tag warning keeps its current shape; the lifecycle
state keeps its `snake_case` serde name in snapshots.

## Crew

- agent: spec-lead
  skills: ssh-mcp-dev, system-internals, protocols
- agent: implement-lead
  skills: ssh-mcp-dev, rust-lints, rust-idioms, testing, ssh-transport, system-internals, protocols

## Clarifications

Answered on 2026-12-08 from the feature worktree and the cited lines.

### Q-1 Does the lifecycle enum keep `from_u8`/`as_u8` or become `TryFrom`?

It keeps both names. The adapter calls them on the hot path and the
`#[must_use]` shape is part of the current API; F-07 renames methods later,
not this feature. `from_u8` stays total with `Option` and is not `const`:
`slice::get` and `usize::from` are not const-stable on the pinned 1.99.1
toolchain, and `findReferences` plus the compiler show no const caller.
`as_u8` stays `const` because it only matches `self`.

### Q-2 Is a lookup table an enum, or must the match move?

The match on a bare `u8` is what the rule reports. The variant discriminant
carries the byte, the table replaces the match, and the round-trip tests pin
the mapping. `to_wire` matches `self`, which is an enum, not a type code.

### Q-3 Why is `SerialConfig::data_bits` not changed to the enum?

Wrapping the field is F-10f's job under ADR 0011 and the wire feature needs
the schema proof. This feature only removes the decoder match; the config and
the MCP argument stay `u8`.

### Q-4 Does the table size need a constant?

Yes, but it is the literal `110`, not `NoSend as usize + 1`: the `as` cast
would need a new `#[expect(clippy::as_conversions)]` in production, which
ADR 0015 forbids. `wire_table_round_trips_every_known_tag` pins
`WIRE_TAG_TABLE_LEN - 1 == usize::from(MplexTag::NoSend.to_wire())` and
counts the 18 `Some` slots, so a drifted length or a missing entry fails the
test. The lifecycle table is `[_; 4]`; the data-bits decoder is a 9-slot
`Option` table.
