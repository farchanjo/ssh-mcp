# Tasks: Replace The Three Bare Numeric Type Code Switches With Typed

## Task Breakdown

One rule, three file-local edits, one commit. Every task that changes Rust
uses the LSP tool for symbols, never `grep`: `documentSymbol` before reading
a file whole, `workspaceSymbol` with a query for a symbol known by name,
`findReferences` before removing a function. Text search is allowed for a log
line, an error string or a Markdown/TOML/CUE file.

Build rules: `CARGO_BUILD_JOBS=4`; dev profile; no `-j`, no `--release`, no
`nice`/`taskset`; nextest is the only runner and runs with
`cargo nextest run --test-threads num-cpus`. Every task that changes code
proves with `make gates` before the next task starts.

- [x] **T001 Make the lifecycle state tag an enum discriminant.**
  - **Files:** `src/domain/lifecycle.rs`.
  - **Requirements:** FR-001, I-1, I-6.
  - **Agent:** implement-lead.
  - **Do:** add `#[repr(u8)]` and discriminants `Owned = 0`, `Observed = 1`,
    `Releasing = 2`, `Closed = 3`; add `const STATES: [LifecycleState; 4]`;
    make `as_u8` the exhaustive match and `from_u8` the non-const table
    lookup with `None` outside; keep `#[serde(rename_all = "snake_case")]`,
    `is_terminal` and the derive set. Add `discriminants_match_as_u8`. Do not
    touch the adapter callers.
  - **LSP:** `documentSymbol` on `lifecycle.rs`; `workspaceSymbol` with query
    `LifecycleState`; `findReferences` on `from_u8` and `as_u8` only to
    confirm no signature change.
  - **Check:** the new test and the four existing state tests pass;
    `make gates`.

- [x] **T002 Make the mplex wire tag an enum discriminant.**
  - **Files:** `src/adapters/rsync/wire/io.rs`.
  - **Requirements:** FR-002, I-2, I-4.
  - **Agent:** implement-lead.
  - **Do:** add `#[repr(u8)]` and the biased byte on every fieldless
    variant (`Data = 7` … `NoSend = 109`); add `WIRE_TAG_TABLE_LEN` and
    `WIRE_TAGS`; make `from_wire` the table lookup with the `Unknown(byte)`
    fallback; keep `to_wire` as a match on `self`; keep `is_fatal`,
    `is_advisory` and the frame dispatch. Add
    `wire_table_round_trips_every_known_tag`.
  - **LSP:** `documentSymbol` on `io.rs`; `workspaceSymbol` with query
    `MPLEX_BASE`; `findReferences` on `from_wire` and `to_wire`.
  - **Check:** all `rsync::wire::io` tests pass; the pinned byte test is
    unchanged; `make gates`.

- [x] **T003 Make the serial data-bits decoder a type.**
  - **Files:** `src/adapters/serial/state.rs`.
  - **Requirements:** FR-003, I-3.
  - **Agent:** implement-lead.
  - **Do:** add private `SerialDataBits` (`Five = 5` … `Eight = 8`) with
    `TryFrom<u8>` and `into_tokio`; convert in `open_native_stream` and keep
    `SerialOpenError::InvalidDataBits(config.data_bits)`; remove
    `into_tokio_data_bits`; update
    `data_bits_outside_5_to_8_is_rejected`; add
    `data_bits_try_from_maps_every_accepted_width`.
  - **LSP:** `documentSymbol` on `state.rs`; `findReferences` on
    `into_tokio_data_bits` before removal; `prepareCallHierarchy` on
    `open_native_stream`.
  - **Check:** the serial tests pass; `make gates`.

- [x] **T004 Prove the gate and the retirement.**
  - **Files:** none.
  - **Requirements:** FR-004, FR-005.
  - **Agent:** implement-lead.
  - **Do:** run `make dev && make tools-export-check` (no diff), the v7
    smoke suite, and `speckit validate --offline` twice. The rule must be
    zero on both runs and the total 6,235 with no other rule increased.
    Record both runs in the task tick.
  - **Runs:** run 1 exit 0, `switch.type-code` 0, total 6,235; run 2 exit 0,
    `switch.type-code` 0, total 6,235. Delta vs baseline: -3
    `switch.type-code`, +1 `name.hard-to-describe` (a new binding, not a
    regression of an owned rule). `make gates` green (lib 2,461, integration
    2,724); `make tools-export-check` exit 0; `speckit verify` 5/5.
  - **Check:** every command exits 0; the second validate is byte-for-byte
    the first on the rule lines.

- [x] **T005 Commit.**
  - **Files:** all of T001 to T004.
  - **Agent:** owner (main session).
  - **Do:** `speckit validate`, `speckit commit check --message
    "refactor(lifecycle): replace three type-code switches with enums"`,
    then commit.
  - **Commit:** pending, follows immediately.

## Dependencies

- T001, T002 and T003 are independent; the order above groups domain,
  protocol and configuration.
- T004 follows the three code tasks.
- T005 follows T004.
- No external system is needed.
