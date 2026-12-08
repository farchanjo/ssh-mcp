# Implementation Plan: Replace The Three Bare Numeric Type Code Switches With Typed

## Overview

One rule, three independent decoders, one commit. Each decoder moves from a
`match` on a `u8` literal set to a `#[repr(u8)]` enum whose fieldless
variants carry the canonical byte, plus a `const` table for the decode. The
encoded bytes, the decoded values, the error variants and the rendered text
do not move.

The work is confined to `src/domain/lifecycle.rs`,
`src/adapters/rsync/wire/io.rs` and `src/adapters/serial/state.rs`, plus the
corpus. No MCP artifact changes. `doc/arch/adr/0016-...md` is the feature
record; ADR 0015 is the program gate.

`research.md` is not created: the three sites and their callers are read in
place and cited below. Every fact was read from the feature worktree at the
commit `speckit specify` branched from.

## Technical Approach

### 1. Lifecycle state tag (FR-001, I-1, I-6)

`LifecycleState` (`src/domain/lifecycle.rs:48`) gains `#[repr(u8)]` and the
discriminants `Owned = 0`, `Observed = 1`, `Releasing = 2`, `Closed = 3`.
The discriminant is the single declaration of the code. `as_u8` (`:70`)
becomes an exhaustive match over `self` returning the tag. `from_u8` (`:83`)
indexes `STATES` and is not `const`: `slice::get` and `usize::from` are not
const-stable on the pinned 1.99.1 toolchain, and no const caller exists.

```rust
pub fn from_u8(tag: u8) -> Option<Self> {
    STATES.get(usize::from(tag)).copied()
}
```

with `const STATES: [LifecycleState; 4] = [...]` above the impl. The match is
on `Option<&Self>`, not on the byte. No `as` cast is used, so no
`#[expect(clippy::as_conversions)]` is added.

Serde stays `#[serde(rename_all = "snake_case")]`; the string form does not
change. The refcount adapter (`src/adapters/lifecycle/refcount.rs:151`,
`:195`, `:238-252`, `:735`) and the grace timer
(`src/adapters/lifecycle/grace_timer.rs:131-132`, `:252`, `:282`, `:432`,
`:455`, `:498`) keep their calls unchanged.

Tests: `state_encodes_to_distinct_u8_tags`,
`state_from_u8_round_trips`, `state_from_u8_rejects_unknown_tag`,
`state_ordering_via_as_u8_is_strictly_monotonic` and the serde tests stay
green. New `discriminants_match_as_u8` casts each variant (`state as u8`)
in test code and asserts the match and the discriminant agree, and that
`from_u8` returns the state.

### 2. Mplex wire tag (FR-002, I-2, I-4)

`MplexTag` (`src/adapters/rsync/wire/io.rs:86`) gains `#[repr(u8)]` and the
biased wire byte as the discriminant of every fieldless variant (`Data = 7`,
`ErrorXfer = 8`, …, `NoSend = 109`). `Unknown(u8)` stays the last variant.

Add `const WIRE_TAG_TABLE_LEN: usize = 110;` (the literal; `NoSend as
usize + 1` would need an `#[expect(clippy::as_conversions)]`, which ADR 0015
forbids) and `const WIRE_TAGS: [Option<MplexTag>; WIRE_TAG_TABLE_LEN]`, with
`Some(tag)` at the 18 known offsets and `None` in the gaps and below
`MPLEX_BASE`. `from_wire` (`:132`) indexes the table, is not `const` for the
same reason as `from_u8`, and falls back to `Unknown(byte)`:

```rust
pub fn from_wire(byte: u8) -> Self {
    match WIRE_TAGS.get(usize::from(byte)) {
        Some(Some(tag)) => *tag,
        _ => Self::Unknown(byte),
    }
}
```

`to_wire` (`:159`) keeps a match on `self` and returns the literal for each
known variant and the preserved byte for `Unknown`. `is_fatal` (`:188`) and
`is_advisory` (`:199`) keep their arms. The frame dispatch
(`dispatch_oob_frame`, `:442`) and `read_frame`/`read_byte` (`:252`, `:362`)
keep their semantics.

Tests: `tag_wire_bytes_match_rsync_h` (`:704`) pins every byte and stays
green; `tag_unknown_preserves_byte` (`:728`) pins the fallback; the
round-trip test (`:676`) stays. New `wire_table_round_trips_every_known_tag`
casts each variant (`tag as u8`) in test code, asserts
`WIRE_TAG_TABLE_LEN - 1 == usize::from(MplexTag::NoSend.to_wire())`, counts
the 18 `Some` slots, asserts `Some(tag) => tag.to_wire() == index`, and
asserts the gaps and `0..7` decode to `Unknown`.

### 3. Serial data bits (FR-003, I-3)

Add a local enum above `into_tokio_data_bits` (`src/adapters/serial/state.rs:538`):

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum SerialDataBits {
    Five = 5,
    Six = 6,
    Seven = 7,
    Eight = 8,
}

impl SerialDataBits {
    const fn into_tokio(self) -> SerialDataBits { /* tokio_serial variant */ }
}

impl TryFrom<u8> for SerialDataBits { /* table or match */ }
```

`SerialDataBits::into_tokio` returns `tokio_serial::DataBits`; the name of
the method stays. `open_native_stream` (`:361-363`) becomes
`SerialDataBits::try_from(config.data_bits).map_err(|_|
SerialOpenError::InvalidDataBits(config.data_bits))?` and then
`.data_bits(data_bits.into_tokio())`. Remove `into_tokio_data_bits`.

If `TryFrom`'s body is a `match` over the byte and the validator still fires,
the body indexes a `const [Option<SerialDataBits>; 9]`; the plan settles it
by the zero finding, and the ADR records the table as the accepted shape.

Tests: `data_bits_outside_5_to_8_is_rejected` (`:837`) updates to
`SerialDataBits::try_from`; `config_new_sets_8n1_defaults` (`:789`) stays.
New `data_bits_try_from_maps_every_accepted_width` asserts the four
successes and their `tokio_serial` values.

### 4. No behavior or wire change (FR-004)

No call site outside the three files. The v7 smoke suite runs unchanged. The
tool catalogue is generated from the MCP DTOs, which this feature does not
touch; `make tools-export-check` is still run as the guard.

### 5. Retirement (FR-005)

After the commit, `speckit validate --offline` runs twice. `switch.type-code`
must be zero on both, and the total must be 6,234 (6,237 minus 3) with no
other rule increased. `speckit missing --offline` drops the item once the
50-run window rolls past the last firing run.

## Decisions

### D-1 Discriminant carries the code

The enum variant is the code. A `const` table decodes; the round-trip test
proves the table and the cast agree. This is the only shape that removes the
`u8` match.

### D-2 Unknown mplex bytes stay total

`from_wire` cannot fail today and does not start. An unknown byte is
`Unknown(byte)` and round-trips; the table lookup is bounded.

### D-3 Lifecycle keeps `from_u8`/`as_u8`

The adapter calls them on the hot path. `as_u8` stays `const` (it matches
`self`); `from_u8` becomes non-const because `slice::get` and
`usize::from` are not const-stable on 1.99.1, and no const caller exists.
F-07 renames methods later; this feature does not.

### D-4 Data bits stay a `u8` field

`SerialConfig::data_bits` and the MCP argument stay `u8`; only the decoder
becomes a type. Wrapping the field is F-10f under ADR 0011.

### D-5 One commit

The three edits are independent but share one rule and one census. Splitting
them would produce three commits that each leave the rule partly red.

## File Map

| File | Requirement |
| --- | --- |
| `src/domain/lifecycle.rs` | FR-001 (enum, table, tests) |
| `src/adapters/rsync/wire/io.rs` | FR-002 (enum, table, tests) |
| `src/adapters/serial/state.rs` | FR-003 (enum, conversion, tests) |
| `doc/arch/adr/0016-replace-the-three-bare-numeric-type-code-switches-with-typed.md` | FR-005 record |
| `doc/arch/sdd/011-.../spec.md`, `plan.md`, `tasks.md` | FR-005 |
| `doc/arch/specs/features/replace-the-three-bare-numeric-type-code-switches-with-typed.feature` | FR-001 to FR-005 |
| `doc/arch/schemas/replace-the-three-bare-numeric-type-code-switches-with-typed.cue` | FR-001 to FR-003 |
| `doc/arch/quality/code-quality-roadmap.md` | program record |

## Verification Plan

In the dev profile, `CARGO_BUILD_JOBS=4`, in this order:

1. `make check`
2. `make fmt`
3. `make lint-dev`
4. `cargo nextest run --lib lifecycle`
5. `cargo nextest run --lib rsync::wire::io`
6. `cargo nextest run --lib serial::state`
7. `make gates`
8. `make dev && make tools-export-check`
9. `cargo nextest run --test v7_rsync_smoke`
10. `speckit validate --offline` twice

No release build, no install, no signing (P-07). Navigation uses
`documentSymbol` on each file before the edit, `workspaceSymbol` with
`MPLEX_BASE`, `LifecycleState` and `SerialDataBits` for the cross-check, and
`findReferences` on `into_tokio_data_bits` before removing it.

## Constitution

- **P-01** — the enums stay in their layer; no import moves.
- **P-02** — the lifecycle encoding stays one `AtomicU8`; the enum is `Copy`,
  `Eq` and `Hash`; no lock is added.
- **P-03** — no `unwrap`, `expect` or `panic!`; the table lookups are total.
- **P-04** — the mplex bytes are pinned by tests and do not move.
- **P-05** — no tool, argument, response line or default changes.
- **P-06** — `make gates` is the definition of done.
- **P-08** — ADR 0016 is written before the code.
- **P-09** — names and documents are en-US.
- **D-02** — the artifact is fixed; no rule is waived.
- **D-05** — the type code becomes an enum.
- **D-08** — the data-bits failure stays a typed error.
- **D-12** — one rule, three small edits, one commit.

## Rollback

Revert the commit. Three file-local changes, no data migration, no
configuration key, no wire change.

## Open Decisions

The three questions of ADR 0016 are settled by the owner before the code:
where the lifecycle discriminants live, the table-length constant name, and
whether the data-bits enum stays in `state.rs`. None blocks the plan.
