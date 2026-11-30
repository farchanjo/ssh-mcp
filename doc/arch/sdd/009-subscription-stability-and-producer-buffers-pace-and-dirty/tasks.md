# Tasks: Subscription Stability and Producer Buffers

## Task Breakdown

Six batches, in the order they run. Every file named below is in the file map
of `plan.md`; every test is in the acceptance set of `spec.md`. The plan
decisions D-1 to D-9 are settled and are not reopened here.

Build rules for every task that builds: `RUSTC_WRAPPER=sccache` and
`CARGO_BUILD_JOBS=4` stay exported; no `-j`, no `--release`, no
`nice`/`taskset`; tests run with `cargo nextest run --test-threads num-cpus`,
never `cargo test`; no test is ignored, removed or weakened. The standard test
module allowance of `plan.md` §12 is the only new lint allowance.

Batches 1, 2 and 3 land in this order because the terminal path reads the
pending state (batch 1) and the read cap needs compensation (batch 3). Batch 4
needs the inline gate from batch 1. Batch 5 needs the windowed port from
batch 3. Batch 6 runs last.

## Batch 1 — Config, `FlushState`, pacing and zero-allocation maps

Requirements: FR-001, FR-002, FR-003, FR-004, FR-017 (map and allocator part).

- [x] **T001 Add the cooldown resolver and the three new config entries.**
  - **Files:** `src/adapters/config/internal/mod.rs`.
  - **Requirements:** FR-004, FR-014, FR-018.
  - **Agent:** implement-lead.
  - **Do:** add `DEFAULT_NOTIFY_FLUSH_NOW_MIN_MS = 10`,
    `NOTIFY_FLUSH_NOW_MIN_MS_MAX = 1_000`,
    `DEFAULT_RESOURCE_READ_MAX_BYTES = 64 * 1024`,
    `RESOURCE_READ_MAX_BYTES_MIN = 1_024`,
    `RESOURCE_READ_MAX_BYTES_MAX = 1_048_576`,
    `DEFAULT_INLINE_PUSH_COALESCE_MS = 10`,
    `INLINE_PUSH_COALESCE_MS_MAX = 1_000`, the three env-var constants and the
    three resolvers with the documented clamps and `0` escapes. Add the
    resolver tests (default, clamp, `0`).
  - **Check:** the new resolver tests pass; the existing config tests stay
    green; `cargo check --all-features --all-targets` exits 0 with 0 warnings.

- [x] **T002 Add the shared `FlushState` module.**
  - **Files:** `src/adapters/subscription/flush_state.rs` (new),
    `src/adapters/subscription/mod.rs`.
  - **Requirements:** FR-001, FR-002, FR-003, FR-004.
  - **Do:** implement `FlushState` with `bytes: AtomicUsize`,
    `dirty: AtomicBool`, `mark_dirty` (`Release`), `add` (`Relaxed`, returns
    the previous value), `take` (`AcqRel` flag, `Relaxed` bytes, returns
    `(dirty, bytes)`) and `new`. Add unit tests for the gate and the
    concurrent `take`/`add` invariant.
  - **Check:** the unit tests pass; no `Mutex`/`RwLock` appears.

- [x] **T003 Convert the hot maps to per-kind arrays in both registries.**
  - **Files:** `src/adapters/subscription/memory_registry.rs`,
    `src/adapters/subscription/legacy.rs`,
    `src/ports/subscriber_registry.rs`.
  - **Requirements:** FR-017.
  - **Do:** add `ResourceKind::COUNT` and `const fn index()` to the port enum
    and the legacy enum; replace `wakers`, `flush_now`, `bytes_since_flush`,
    `sequence_counters` and `event_tails` with
    `[DashMap<String, V>; ResourceKind::COUNT]` built with
    `std::array::from_fn(|_| DashMap::new())`; keep `debounce_tasks` keyed by
    the tuple. Convert every access to
    `self.map[kind.index()].get(resource_id)` / `.entry(resource_id.to_string())`
    / `.remove(resource_id)`. `bytes_since_flush` holds `Arc<FlushState>` and
    keeps its name.
  - **Check:** every existing registry test compiles and passes unchanged;
    `grep -n 'to_string()'` over the five accessors shows it only on insert.

- [x] **T004 Gate the `waker` and force-flush arms and add the cooldown.**
  - **Files:** `src/adapters/subscription/memory_registry.rs`,
    `src/adapters/subscription/legacy.rs`.
  - **Requirements:** FR-001, FR-002, FR-003, FR-004.
  - **Do:** make `poke` mark dirty then notify; make `record_bytes` early
    return only on `bytes_added == 0`, add bytes, and notify `flush_now` only
    on a non-zero threshold crossing. Rewrite `broadcast_and_reset` to
    `take`, skip when `!dirty && bytes == 0`, and otherwise broadcast. Add the
    `pace` helper over `Option<Instant>`, the nested biased `select!` with
    `flush_now` first, the `byte_triggered_flushes` increment on both the
    `flush_now` arm and the `via_flush` path, `saturating_add`, and the
    keepalive that always broadcasts and clears. Apply the identical change to
    the legacy loop.
  - **Check:** the pacing tests of `spec.md` FR-001 to FR-004 pass on both
    registries, including the zero-byte poke, the zero threshold, the stale
    permit and the cooldown ceiling; `record_bytes_fires_at_threshold_boundary`
    and `assert_one_delivery` stay green; Python S13, S14, S15 and S20 stay
    green.

- [x] **T005 Add the allocation-free fast-path proof.**
  - **Files:** `tests/allocation_free_fast_path.rs` (new).
  - **Requirements:** FR-017.
  - **Do:** install a counting `#[global_allocator]`, warm one resource, then
    assert zero allocations for `record_bytes_with_tail`, `next_seq` and
    `poke`; assert one allocation on a cold key.
  - **Check:** the test passes in its own binary; `cargo nextest run --tests
    --features test-fixtures -E 'test(allocation_free)'` exits 0.

## Batch 2 — End port, terminal paths, health lane, GC, reaper and cleanup

Requirements: FR-005, FR-006, FR-007, FR-008, FR-009, FR-010, FR-011, FR-012,
FR-013, FR-019.

- [x] **T006 Add the `ResourceEndSink` port and its composition adapter.**
  - **Files:** `src/ports/resource_end.rs` (new), `src/ports/mod.rs`,
    `src/composition/resource_end.rs` (new).
  - **Requirements:** FR-005, FR-006, FR-009, FR-013.
  - **Do:** add the `end`/`terminal` trait with the defaulted `terminal`;
    implement `SubscriptionEndSink` over `SUBSCRIPTION_REGISTRY`
    (`next_seq` + `poke` + `end_resource`). Inject
    `Option<Arc<dyn ResourceEndSink>>` plus `with_resource_end` into
    `RsyncSyncDeps`, `DisconnectSessionUseCase` and `DisconnectAgentUseCase`;
    `with_lifecycle` leaves it `None`.
  - **Check:** a fake sink records both calls; the existing constructors
    compile unchanged.

- [x] **T007 Add the three defaulted `ProducerForwarder` methods.**
  - **Files:** `src/ports/notifier.rs`.
  - **Requirements:** FR-005, FR-011, FR-016.
  - **Do:** add exactly `fn forward_compensate_truncation(&self, uri: &str,
    bytes_dropped: u64)`, `fn forward_resource_end(&self, kind: ResourceKind,
    id: &str)` and `fn forward_gc_closed_lanes(&self) -> usize`, each with a
    no-op default body and a doc comment naming its caller.
  - **Check:** every existing `ProducerForwarder` fake compiles without an
    edit; a unit test calls each default and asserts the no-op (`0` for the
    count).

- [x] **T007a Add the three `LaneNotifierBridge` methods.**
  - **Files:** `src/ports/notifier.rs`.
  - **Requirements:** FR-005, FR-011, FR-018.
  - **Do:** add `fn close_lanes<'a>(&'a self, uri: &'a str) ->
    Pin<Box<dyn Future<Output = ()> + Send + 'a>>`, `fn gc_closed_lanes(&self)
    -> Vec<String>` and `fn remove_inline_channel(&self, uri: &str)`, the last
    two defaulted to `Vec::new()` and `()`.
  - **Check:** every existing `LaneNotifierBridge` fake compiles; a unit test
    calls each default.

- [x] **T008 Implement resource end in both registries.**
  - **Files:** `src/adapters/subscription/memory_registry.rs`,
    `src/adapters/subscription/legacy.rs`,
    `src/adapters/subscription/lane_bridge.rs`.
  - **Requirements:** FR-005, FR-012, FR-013, FR-019.
  - **Do:** add `end_resource` (guarded by `Handle::try_current`) and the
    public `finish_resource`; implement the broadcast, lane close, peer drop,
    `force_stop_uri` and `remove_resource_state` order. Add
    `peers_for_uri`. Implement `close_lanes`, `gc_closed_lanes` and
    `remove_inline_channel` on `LaneFanoutBridge`; implement the forwarder
    methods on `MemoryRegistry` and the local end on `SubscriptionRegistry`.
  - **Check:** `double_terminal_is_a_noop`,
    `terminal_racing_open_leaves_one_live_consumer` (200 rounds),
    `terminal_racing_close_is_idempotent` (200 rounds),
    `resource_end_removes_every_per_resource_map`,
    `post_terminal_read_restarts_at_zero` and
    `consumer_stop_keeps_the_sequence_and_tail` pass.

- [x] **T009 Wire every adapter terminal path.**
  - **Files:** `src/adapters/ssh/internal/client.rs`,
    `src/adapters/ssh/russh_adapter.rs`,
    `src/adapters/sftp/internal/sftp.rs`,
    `src/adapters/serial/state.rs`.
  - **Requirements:** FR-005, FR-007, FR-008.
  - **Do:** add the end call to command complete/fail/cancel/timeout, shell
    close, remote shell EOF (after the tail flush and through the two new
    `ShellReaderHandles` sinks), transfer finalizers, serial close and serial
    reader EOF (after `next_seq` + `poke`). Add `forward_id: Arc<str>` to
    `ForwardRecord` and end both forward paths.
  - **Check:** `shell_close_delivers_the_pending_bytes_then_closes_the_lane`,
    `remote_shell_eof_closes_the_lane_and_marks_the_shell_closed`,
    `command_completion_…`, `command_cancel_…`, `transfer_terminal_…`,
    `serial_close_…`, `serial_reader_eof_…` and `forward_close_…` pass.

- [x] **T010 Close the health lane and end the session in both cascades.**
  - **Files:** `src/application/disconnect_session.rs`,
    `src/application/disconnect_agent.rs`.
  - **Requirements:** FR-005, FR-006.
  - **Do:** call `close_lanes_for_resource(session_id)` and
    `resource_end.terminal(Session, session_id)` after the other resources;
    adapt and rename the two tests.
  - **Check:** `session_disconnect_closes_the_health_lane_too` and
    `agent_disconnect_closes_the_health_lane_too` pass.

- [x] **T011 Implement the lifetime reaper.**
  - **Files:** `src/adapters/subscription/subscriber_lane.rs`.
  - **Requirements:** FR-010.
  - **Do:** add `opened_at_ms`, `last_activity_ms`, `reaper`,
    `reaper_cancel`, `ensure_reaper`, the `Drop` cancel and the activity
    stores in `record_notify`/`advance_cursor`; spawn from `open_lane`; drop
    the upgraded `Arc` before every await.
  - **Check:** `auto_close_lane_is_reaped_after_grace_window`,
    `lease_lane_outlives_its_ttl`, `auto_close_activity_extends_the_grace_window`,
    `auto_close_zero_grace_closes_on_the_first_tick`,
    `lease_zero_ttl_closes_on_the_first_tick`,
    `manual_lane_is_never_reaped`,
    `close_after_expiry_returns_sub_not_found` and
    `no_composition_task_outlives_the_composition` pass.

- [x] **T012 Wire the peer GC tick.**
  - **Files:** `src/adapters/subscription/legacy.rs`,
    `src/adapters/subscription/memory_registry.rs`.
  - **Requirements:** FR-011.
  - **Do:** call `forward_gc_closed_lanes` from `run_peer_gc_tick`; implement
    it as `gc_closed_peers`, `bridge.gc_closed_lanes()` and one
    `end_resource` per URI.
  - **Check:** `gc_closes_lanes_of_closed_peers` and
    `gc_calls_the_hexagonal_registry` pass; the legacy GC tests stay green.

- [x] **T013 Prove the release and the layering.**
  - **Files:** `src/adapters/subscription/memory_registry.rs`,
    `src/adapters/subscription/lane_bridge.rs` (tests).
  - **Requirements:** FR-013.
  - **Do:** add `terminal_cleanup_holds_no_strong_cycle`; keep
    `adapter_and_bridge_are_released_after_drop`; add the text check that no
    adapter imports `crate::application` and no application module imports
    `crate::adapters`.
  - **Check:** both release tests pass; the grep is empty.

## Batch 3 — Bounded reads, UTF-8 pagination and truncation forwarding

Requirements: FR-014, FR-015, FR-016.

- [x] **T014a Add the three pure window helpers.**
  - **Files:** `src/application/read_resource.rs`.
  - **Requirements:** FR-014, FR-015.
  - **Do:** add `window_end(start, len, max) -> u64`,
    `utf8_safe_end(bytes, start, proposed) -> usize` (at most three
    continuation-byte back-steps, never below `start`) and
    `split_combined_window(stdout, stderr, start, max) -> (Bytes, Bytes, u64)`
    (stdout first, stderr with the remainder). Add unit tests for `max == 0`,
    `max` past the tail, an exact boundary and a four-byte code point across
    the boundary.
  - **Check:** the helper unit tests pass; no caller changes yet.

- [x] **T014b Add the use-case field and apply the cap in three readers.**
  - **Files:** `src/application/read_resource.rs`.
  - **Requirements:** FR-014, FR-015.
  - **Do:** add `max_read_bytes: usize` to `ReadResourceUseCase` plus the
    getter; apply the helpers in `read_shell`, `read_command` and
    `forward_events_tail`, advancing the cursor only by the returned bytes.
  - **Check:** `read_shell_is_capped_per_call`, `read_command_is_capped_per_call`,
    `read_forward_is_capped_per_call`,
    `auto_cursor_paginates_without_skip_or_freeze` and
    `cap_boundary_is_utf8_safe` pass; the six existing cursor tests stay
    green.

- [x] **T015 Cap the serial short-circuit.**
  - **Files:** `src/infra/mcp/resource_handlers.rs`.
  - **Requirements:** FR-014, FR-015.
  - **Do:** pass `use_case.max_read_bytes()` into `try_serial_read`; bound the
    slice and advance by the returned length.
  - **Check:** `read_serial_is_capped_per_call` passes; S1, S7, S11, S12 and
    S19 stay green.

- [x] **T016 Forward truncation compensation.**
  - **Files:** `src/adapters/subscription/legacy.rs`,
    `src/adapters/subscription/memory_registry.rs`,
    `src/adapters/serial/state.rs`.
  - **Requirements:** FR-016.
  - **Do:** call `forward_compensate_truncation` from the legacy method;
    implement it over `compensate_truncation`; add
    `compensate_peer_cursor` and call it from `flush_serial_buffer`.
  - **Check:** `compensate_truncation_reaches_the_hexagonal_cursor`,
    `auto_cursor_survives_a_ring_wrap` and
    `serial_cursor_is_compensated_on_truncation` pass; the existing
    compensation tests stay green.

- [x] **T017 Apply the cap in the command renderer.**
  - **Files:** `src/infra/mcp/resource_handlers.rs`,
    `src/application/read_resource.rs`.
  - **Requirements:** FR-014, FR-015.
  - **Do:** pass the resolved cap through `render_outcome` and
    `render_command_body`; map `0` to `usize::MAX`; keep the command window
    split so no counted byte is dropped.
  - **Check:** `command_render_does_not_drop_bytes_counted_into_the_cursor`
    (128 KiB and `0`) and `command_render_honours_the_resolved_cap` pass;
    `read_resource_shell_returns_bytes_and_meta` and
    `read_resource_command_returns_block_payload_with_meta` stay green.

## Batch 4 — Inline gate, coalescing, `bytes_sent` and mux lifetime

Requirements: FR-017 (inline gate), FR-018, FR-020.

- [x] **T018 Add the inline-lane atomic gate.**
  - **Files:** `src/adapters/subscription/subscriber_lane.rs`,
    `src/adapters/subscription/lane_bridge.rs`,
    `src/adapters/subscription/memory_registry.rs`.
  - **Requirements:** FR-017.
  - **Do:** add `inline_lanes: AtomicUsize`, increment on `false -> true`,
    decrement on `true -> false` and on removal of an opted-in lane, expose
    `has_inline_lanes` on the bridge, and short-circuit
    `record_bytes_with_tail` before `format_uri`.
  - **Check:** `inline_lane_counter_tracks_opt_in_and_close` and the
    allocation test pass.

- [x] **T019 Coalesce the synchronous inline path.**
  - **Files:** `src/adapters/subscription/lane_bridge.rs`.
  - **Requirements:** FR-018.
  - **Do:** carry `Bytes` on the channel, accumulate in the consumer, sleep
    the coalescing window, drain once more, skip paused and peerless lanes,
    mint `seq`/`cursor_after` at flush time, cap the pending window and keep
    the full-channel drop.
  - **Check:** `inline_burst_is_coalesced`,
    `coalesced_fragments_keep_seq_and_cursor_monotonic`,
    `inline_coalesce_zero_ships_per_write` and
    `back_to_back_inline_writes_delivered_in_seq_order` pass; the async-path
    tests stay green.

- [x] **T020 Record the delivered byte count on the legacy notify.**
  - **Files:** `src/adapters/subscription/lane_bridge.rs`.
  - **Requirements:** FR-018.
  - **Do:** make `notify_lanes` pass its byte count to `ship_legacy_notify`
    and `record_notify` instead of an empty slice.
  - **Check:** `legacy_notify_records_the_delivered_byte_count` passes;
    `notify_lanes_legacy_path_unchanged_when_inline_off` stays green except
    for the `bytes_sent` assertion.

- [x] **T021 Make the mux drain and the outbound consumer exit on drop.**
  - **Files:** `src/adapters/subscription/channel_mux.rs`,
    `src/composition/prod.rs`.
  - **Requirements:** FR-020.
  - **Do:** add `drain: OnceLock`, `spawn_drain_once`, the `Weak` loop with
    cloned `waker`/`shutdown` and the `Drop` cancel/notify;
    `register_lane(self: &Arc<Self>, ...)`; add `spawn_outbound_consumer` and
    call it from `build_use_cases`.
  - **Check:** `replay_reaches_the_consumer` and
    `no_composition_task_outlives_the_composition` pass; the chaos mux test
    stays green.

## Batch 5 — Chunked buffers, windowed port and loom

Requirements: FR-021, FR-022.

- [x] **T022 Add `ChunkedBytes`.**
  - **Files:** `src/adapters/ssh/internal/chunked.rs` (new),
    `src/adapters/ssh/internal/mod.rs`.
  - **Requirements:** FR-021, FR-022.
  - **Do:** implement `blocks: Arc<[Bytes]>`, `tail: Bytes`, `len`,
    `CHUNK_BLOCK_TARGET = 32 * 1024`, the tail-copy push, the freeze, the
    front eviction with a dropped count, `slice_from` and `to_bytes`. Add
    unit tests for small appends, freeze, eviction, oversized chunks and
    window reads.
  - **Check:** the unit tests pass; no `Mutex`/`RwLock`.

- [x] **T023 Move the shell and command histories to `ChunkedBytes`.**
  - **Files:** `src/adapters/ssh/internal/shell.rs`,
    `src/adapters/ssh/internal/async_command.rs`,
    `src/adapters/ssh/internal/client.rs`,
    `src/adapters/ssh/russh_adapter.rs`,
    `src/adapters/serial/state.rs`.
  - **Requirements:** FR-021, FR-022.
  - **Do:** replace the `Bytes`/`Vec<u8>` payloads, store a fresh snapshot
    per publish, increment `produced_total` before eviction, feed the dropped
    count to compensation, and keep the cap `0` unbounded and the tail of an
    oversized chunk.
  - **Check:** `chunked_append_copies_only_the_new_chunk`,
    `chunked_eviction_keeps_the_cap`, `snapshot_shares_chunks`,
    `serial_flush_shares_chunks`, the two `flush_shell_buffer_*` tests and the
    property tests pass.

- [x] **T024 Add the windowed `OutputStreamPort` methods.**
  - **Files:** `src/ports/output_stream.rs`,
    `src/adapters/output_stream/russh_output.rs`,
    `src/application/read_resource.rs`.
  - **Requirements:** FR-014, FR-021.
  - **Do:** add `shell_len`, `command_len`, `snapshot_shell_window` and
    `snapshot_command_window` with defaults; override in the adapter with the
    chunk traversal; switch the read paths to them.
  - **Check:** the cap and pagination tests pass; the `russh_output` snapshot
    tests pass with the accessor.

- [x] **T025 Add the loom model.**
  - **Files:** `tests/lockfree_invariants.rs`.
  - **Requirements:** FR-022.
  - **Do:** add the `ChunkHistory` model with one writer append/evict and one
    reader snapshot; assert a complete suffix and the cap.
  - **Check:** `RUSTFLAGS="--cfg loom" cargo test --test lockfree_invariants`
    passes.

## Batch 6 — Corpus, gate and live probe

Requirements: FR-023, FR-024, NFR-001 to NFR-011.

- [x] **T026 Sync the corpus.**
  - **Files:** `session.md`, `doc/arch/functional/functional.md`,
    `doc/arch/observability/observability.md`, `docs/CONFIGURATION.md`,
    `CHANGELOG.md`.
  - **Requirements:** FR-024.
  - **Do:** mark every defect of `research.md` §1 repaired, add the F8 rows,
    correct the metrics table (mux drain runs, `bytes_sent` moves,
    `queue_depth` stays `0`, terminal cleanup removes the maps), document the
    three variables and the behavior change. No catalogue file changes.
  - **Check:** `git diff --stat docs/TOOL_CATALOG.md docs/tool-catalog.json` is
    empty; every `research.md` §1 defect has a repair mark.

- [x] **T027 Run the full gate.**
  - **Files:** none.
  - **Requirements:** FR-023, FR-024.
  - **Do:** run every command of `plan.md` §Verification Plan, one cargo
    invocation at a time, including `cargo audit` and all seven Python suites.
  - **Check:** every command exits 0 except `cargo audit` (exit 1 on
    `RUSTSEC-2026-0543` only); nextest reports at least the base plus new
    count; both catalogue files are `unchanged`.

- [x] **T028 Run the live probe and record the NFRs.**
  - **Files:** `doc/arch/sdd/009-subscription-stability-and-producer-buffers-pace-and-dirty/research.md`.
  - **Requirements:** NFR-001 to NFR-005.
  - **Do:** on the local sshd fixture, run the 5 s `dd` command probe and the
    60 s 80-byte-line shell probe with `sub_open`; sample `ps -o %cpu,rss`
    and count notifications; run the idle 60 s and the inline `dd` probes.
    Record the numbers and the log paths.
  - **Check:** command CPU < 30%, shell CPU < 10% and RSS growth < 10 MiB,
    idle notifications at most two, inline rate at most 500/s, all bytes
    reconstructed.

- [x] **T029 Validate and verify the corpus.**
  - **Files:** none.
  - **Requirements:** FR-024.
  - **Do:** run `speckit validate` and `speckit verify --changed`.
  - **Check:** validate exits 0 with 0 errors and 0 warnings; changed-scenario
    verification reports 0 failed.

- [x] **T030 Prove the delivered tree matches the plan.**
  - **Files:** none.
  - **Requirements:** FR-001 to FR-024.
  - **Do:** compare the diff file list with the `plan.md` file map; run
    `git diff --check`; confirm no file outside the map and the feature
    artifacts changed.
  - **Check:** the lists match and the whitespace check is empty.

## Commit Plan

The owner commits; no task stages, commits or pushes.

| # | Header | Files |
| --- | --- | --- |
| 0 | `docs(arch): specify the subscription stability feature` | `doc/arch/sdd/009-.../`, `doc/arch/adr/0009-....md`, `doc/arch/schemas/....cue`, `doc/arch/specs/features/....feature` |
| 1 | `fix(subscription): pace the debouncer and free the hot path` | T001–T005 |
| 2 | `fix(subscription): end resources and reap lanes` | T006–T013 |
| 3 | `fix(resources): bound reads and forward truncation` | T014–T017 |
| 4 | `perf(inline): coalesce bursts and drain the mux` | T018–T021 |
| 5 | `perf(buffers): append chunks without full copies` | T022–T025 |
| 6 | `docs: record the subscription stability feature` | T026–T030 |

## Coverage

| FR | Tasks |
| --- | --- |
| FR-001 | T002, T004, T027, T030 |
| FR-002 | T002, T004, T027, T030 |
| FR-003 | T002, T004, T027, T030 |
| FR-004 | T001, T002, T004, T027, T030 |
| FR-005 | T006, T007, T007a, T008, T009, T010, T027, T030 |
| FR-006 | T006, T010, T027, T030 |
| FR-007 | T009, T027, T030 |
| FR-008 | T009, T027, T030 |
| FR-009 | T006, T009, T027, T030 |
| FR-010 | T011, T027, T030 |
| FR-011 | T007, T012, T027, T030 |
| FR-012 | T008, T027, T030 |
| FR-013 | T006, T008, T013, T027, T030 |
| FR-014 | T001, T014a, T014b, T015, T017, T024, T027, T030 |
| FR-015 | T014a, T014b, T015, T017, T027, T030 |
| FR-016 | T007, T016, T027, T030 |
| FR-017 | T003, T005, T018, T027, T030 |
| FR-018 | T001, T007, T019, T020, T027, T030 |
| FR-019 | T008, T027, T030 |
| FR-020 | T021, T027, T030 |
| FR-021 | T022, T023, T024, T027, T030 |
| FR-022 | T022, T023, T025, T027, T030 |
| FR-023 | T027, T029, T030 |
| FR-024 | T026, T027, T029, T030 |
| NFR-001 to NFR-005 | T028 |
| NFR-006 | T005 |
| NFR-007 | T002, T022, T027 |
| NFR-008 | T008, T011, T027 |
| NFR-009 | T011, T021, T027 |
| NFR-010 | T027 |
| NFR-011 | T026 |

## Dependencies

- T002 needs T001; T003 needs T002; T004 needs T003; T005 needs T004.
- T006, T007 and T007a need T004; T008 needs T006, T007 and T007a; T009
  needs T008; T010 needs T009; T011 and T012 need T008; T013 needs T011.
- T014a needs T008; T014b needs T014a; T015 and T016 need T014b; T017 needs
  T015.
- T018 needs T005; T019 and T020 need T018; T021 needs T019.
- T022 needs T004; T023 needs T022; T024 needs T014 and T023; T025 needs
  T022.
- T026 needs T001 to T025; T027 needs T026; T028 needs T027; T029 and T030
  need T028.
- The probe patches and logs under `/var/tmp/ssh-mcp/` are evidence, not
  tasks. No external system, credential or toolchain change is involved.
