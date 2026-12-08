---
status: accepted
date: 2026-12-07
deciders: [Fabricio Archanjo]
consulted: []
informed: []
---

# Replace the three bare numeric type-code switches with typed enums

## Context and Problem Statement

Three decoders switch over a bare `u8` and the compiler checks none of their
arms: `LifecycleState::from_u8` (`src/domain/lifecycle.rs:83`, `0..=3`),
`MplexTag::from_wire` (`src/adapters/rsync/wire/io.rs:132`, eighteen wire
bytes plus `Unknown`) and `into_tokio_data_bits`
(`src/adapters/serial/state.rs:538`, `5..=8`). `speckit validate --offline`
reports all three as `switch.type-code`; the rule fires in 48 of the last 50
runs. The program order is `doc/arch/quality/code-quality-roadmap.md` (F-01);
ADR 0015 sets the gate and the retirement rule.

The three sites are different kinds of code. The lifecycle tag is an internal
`AtomicU8` encoding shared by `domain` and `adapters/lifecycle/`. The mplex
tag is a wire contract from `rsync.h`, where the biased byte `tag + 7` is
the value on the socket. The data-bits decoder validates a configuration
byte before it reaches `tokio_serial`.

## Decision Drivers

- D-05: a switch over a type code is replaced by an enum.
- P-04: the mplex bytes are wire; the encoded value may not move.
- P-02: the lifecycle tag is hot-path state; the encoding stays a plain
  `u8` in one `AtomicU8` and the enum stays `Copy`, `Eq` and `Hash`.
- D-08: the data-bits decoder keeps its typed error and its `5..=8` bound.
- D-12: three small, independent edits, one per module, with their tests.
- The rule must reach zero without a suppression or a configuration change.

## Considered Options

- **Option A — make the code the discriminant.** `#[repr(u8)]` with the
  canonical value on each fieldless variant; decode through a `const` table;
  unknown mplex bytes stay `Unknown(byte)`; data bits get a local
  `SerialDataBits` with `TryFrom` and an `into_tokio` mapping.
- **Option B — keep the matches and lower the rule.** A suppression demotes
  the finding to `info`; the recurrence item keeps firing. The code shape
  does not change.
- **Option C — a `TryFrom` with a `match` in its body.** The match moves
  behind the trait but is still a match on a `u8`, so the rule may keep
  firing. It is the same amount of code without the proof.
- **Option D — a `phf` or `HashMap` lookup.** A dependency and a runtime
  structure for three tables. The tables are `const` and need neither.

## Decision Outcome

Chosen option: **Option A**.

- `LifecycleState` gains `#[repr(u8)]` and discriminants `0..=3`. `as_u8` is
  `self as u8`; `from_u8` indexes a `const [LifecycleState; 4]` and returns
  `None` outside it. Serde stays a `snake_case` string.
- `MplexTag` gains `#[repr(u8)]` and the biased byte as the discriminant of
  every fieldless variant (`Data = 7` … `NoSend = 109`). A
  `const [Option<MplexTag>; WIRE_TAG_TABLE_LEN]` table decodes;
  `WIRE_TAG_TABLE_LEN` is `NoSend as usize + 1`. `from_wire` falls back to
  `Unknown(byte)`; `to_wire` matches `self` and returns the discriminant or
  the preserved byte.
- `SerialDataBits` is a local `#[repr(u8)]` enum (`Five = 5` … `Eight = 8`)
  with `TryFrom<u8>` and `into_tokio`. `open_native_stream` converts and
  keeps `SerialOpenError::InvalidDataBits(config.data_bits)`. The private
  `into_tokio_data_bits` helper is removed.
- The three edits are independent commits? No: one commit, one rule, three
  modules, each with its tests. F-07 renames methods later; this ADR keeps
  `from_u8`/`from_wire`/`as_u8`/`to_wire`.
- `SerialConfig::data_bits` stays `u8`; wrapping the field is F-10f's under
  ADR 0011.

### Amendment 2026-12-07

The accepted implementation keeps ADR 0015's no-suppression rule and differs
from the text above in three points:

- The `#[repr(u8)]` discriminant is the single declaration of each code.
  `as_u8` and `to_wire` are exhaustive matches over `self`; their agreement
  with the discriminant is pinned by tests that cast each variant
  (`variant as u8`) in test code. No `as` cast is needed in production, so no
  `#[expect(clippy::as_conversions)]` is added.
- `from_u8` and `from_wire` are not `const`: `slice::get` and `usize::from`
  are not const-stable on the pinned 1.99.1 toolchain, and no const caller
  exists. `as_u8` stays `const` because it only matches `self`.
- `WIRE_TAG_TABLE_LEN` is the literal `110`.
  `wire_table_round_trips_every_known_tag` pins
  `WIRE_TAG_TABLE_LEN - 1 == usize::from(MplexTag::NoSend.to_wire())` and
  counts the 18 `Some` slots.

This settles the constant-name and enum-placement questions below: the
constant stays private in the module and the enum stays where it is.

### Consequences

- Good: a new lifecycle state or mplex tag is one variant with its byte, and
  the table test names the missing entry.
- Good: the wire byte is visible at the declaration, so a typo is local.
- Good: the data-bits set has a name and one conversion.
- Good: no behavior, byte, error or wire change; the existing tests stay the
  proof.
- Bad: a `const` table is more lines than a match for the mplex tag (110
  entries of `Option`), and the table must be kept sorted by construction.
- Bad: `#[repr(u8)]` on `MplexTag` makes the discriminant part of the type's
  contract; a future reorder without values changes the wire.
- Bad: `Unknown(byte)` cannot use `self as u8`; `to_wire` keeps one enum
  match.
- Bad: the lifecycle enum gains a representation attribute that serde does
  not use; a reader may confuse the two encodings.

### Confirmation

`cargo nextest run --lib` over the three modules is green;
`tests/v7_rsync_smoke.rs` is green; `make tools-export-check` exits 0 with
no diff; `speckit validate --offline` reports zero `switch.type-code`
findings on two consecutive runs and no other rule rises.

## Pros and Cons of the Options

- **A** — pros: compiler-checked variants, no suppression, wire pinned by
  tests. Cons: tables, `repr` contract, one enum match left in `to_wire`.
- **B** — pros: no code churn. Cons: the finding and the recurrence stay.
- **C** — pros: idiomatic `TryFrom`. Cons: the rule may still fire; no proof
  of retirement.
- **D** — pros: no table code. Cons: a dependency or a runtime map for three
  static mappings.

## More Information

Related: D-05, D-08, D-12, P-02, P-04, ADR 0015. Program entry F-01 in
`doc/arch/quality/code-quality-roadmap.md`. The sites are
`src/domain/lifecycle.rs:83`, `src/adapters/rsync/wire/io.rs:132` and
`src/adapters/serial/state.rs:538`. The rsync byte mapping is
`MPLEX_BASE = 7` (`src/adapters/rsync/wire/io.rs:63`) plus the `rsync.h`
`msgcode` enum.

## Open Decisions

- Does the owner want the lifecycle discriminants kept in `domain` (current)
  or moved beside the `AtomicU8` in the adapter?
- Is `WIRE_TAG_TABLE_LEN` an acceptable name, or should it be a private
  `const` with no exposure?
- Does the data-bits enum live in `state.rs` or in the config module?

## Acceptance

Accepted by the owner on 2026-12-07.

Reviewed: 2026-12-08

Review note: re-read against master; the three decoders are enums and switch.type-code is zero, the amendment shape holds.
