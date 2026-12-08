Feature: Subscription Stability and Producer Buffers
  As the maintainer of the subscription and producer surfaces
  I want idle subscriptions to be silent, terminal resources to release their
  state, reads to be bounded and producer buffers to copy only new bytes
  So that a host can keep a subscription open without a core at 100% and
  without unbounded memory

  # One scenario per FR of spec.md, named with the FR id so the link is
  # machine-checkable. Tags are closed: `@serial` runs the scenario alone,
  # `@security` counts it into the advisory security tally, and `@planned`
  # marks a scenario whose proof does not exist yet. Every proving test is a
  # `#[tokio::test]` with a sync `#[test]` wrapper or a `#[test]`.
  #
  # Decision provenance: the five-area split and the boundary were decided by
  # the orchestrator under the owner's instruction and are registered for the
  # owner's review; the mechanisms are plan decisions (research.md §10,
  # ADR 0009).

  Scenario: FR-001 the waker arm broadcasts only when the resource is dirty
    Given the feature specification mandates "the waker arm broadcasts only when the resource is dirty"
    When  the implementation satisfies: a poke stores a waker permit and another arm broadcasts first
    Then  the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::pacing::waker_flush_with_no_pending_bytes_is_silent_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::pacing::zero_byte_poke_delivers_once_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::pacing::stale_poke_permit_after_a_broadcast_is_silent_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::pacing::threshold_crossing_during_debounce_yields_one_notification_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::pacing::zero_threshold_still_delivers_pending_bytes_sync

  Scenario: FR-002 the force-flush tick is dirty-gated
    Given the feature specification mandates "the force-flush tick is dirty-gated"
    When  the implementation satisfies: the force-flush interval elapses
    Then  the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::pacing::force_flush_with_no_pending_bytes_is_silent_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::pacing::force_flush_delivers_pending_bytes_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::pacing::force_flush_delivers_a_zero_threshold_write_sync

  Scenario: FR-003 the keepalive is the only idle broadcast
    Given the feature specification mandates "the keepalive is the only idle broadcast"
    When  the implementation satisfies: the keepalive interval elapses
    Then  the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::pacing::keepalive_fires_on_an_idle_resource_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::pacing::keepalive_clears_a_pending_window_sync

  Scenario: FR-004 a threshold crossing is rate-limited
    Given the feature specification mandates "a threshold crossing is rate-limited"
    When  the implementation satisfies: 100 threshold windows are recorded in a tight loop
    Then  the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::pacing::flush_now_is_rate_limited_to_the_cooldown_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::pacing::bytes_recorded_during_cooldown_are_delivered_at_the_end_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::pacing::flush_now_with_a_stale_permit_is_silent_sync

  Scenario: FR-005 every terminal path flushes, closes, drops and stops
    Given the feature specification mandates "every terminal path flushes, closes, drops and stops"
    When  the implementation satisfies: the resource reaches a terminal state
    Then  the observable contract holds: proved by crate::adapters::ssh::russh_adapter::tests::terminal::shell_close_delivers_the_pending_bytes_then_closes_the_lane_sync
    And   the observable contract holds: proved by crate::adapters::ssh::russh_adapter::tests::terminal::remote_shell_eof_closes_the_lane_and_marks_the_shell_closed_sync
    And   the observable contract holds: proved by crate::adapters::ssh::internal::command_async::tests::terminal::command_completion_delivers_the_pending_bytes_then_closes_the_lane_sync
    And   the observable contract holds: proved by crate::adapters::ssh::internal::command_async::tests::terminal::command_cancel_delivers_the_pending_bytes_then_closes_the_lane_sync
    And   the observable contract holds: proved by crate::adapters::sftp::internal::sftp::tests::terminal::transfer_terminal_delivers_then_closes_the_lane_sync
    And   the observable contract holds: proved by crate::adapters::serial::state::tests::terminal::serial_close_delivers_then_closes_the_lane_sync
    And   the observable contract holds: proved by crate::adapters::serial::state::tests::terminal::serial_reader_eof_delivers_then_closes_the_lane_sync
    And   the observable contract holds: proved by crate::application::rsync_sync::tests::sync_completed_publishes_then_closes_sync
    And   the observable contract holds: proved by crate::adapters::ssh::russh_adapter::tests::terminal::forward_close_delivers_then_closes_the_lane_sync

  Scenario: FR-006 session and agent disconnect close the health lane
    Given the feature specification mandates "session and agent disconnect close the health lane"
    When  the implementation satisfies: the session or its agent disconnects
    Then  the observable contract holds: proved by crate::application::disconnect_session::tests::session_disconnect_closes_the_health_lane_too_sync
    And   the observable contract holds: proved by crate::application::disconnect_agent::tests::agent_disconnect_closes_the_health_lane_too_sync

  Scenario: FR-007 a remote shell EOF marks the shell closed
    Given the feature specification mandates "a remote shell EOF marks the shell closed"
    When  the implementation satisfies: the reader loop ends
    Then  the observable contract holds: proved by crate::adapters::ssh::russh_adapter::tests::terminal::remote_shell_eof_closes_the_lane_and_marks_the_shell_closed_sync

  Scenario: FR-008 serial close and reader EOF publish a final event then close
    Given the feature specification mandates "serial close and reader EOF publish a final event then close"
    When  the implementation satisfies: the port closes or the reader exits
    Then  the observable contract holds: proved by crate::adapters::serial::state::tests::terminal::serial_close_delivers_then_closes_the_lane_sync
    And   the observable contract holds: proved by crate::adapters::serial::state::tests::terminal::serial_reader_eof_delivers_then_closes_the_lane_sync

  Scenario: FR-009 rsync terminal states publish and close
    Given the feature specification mandates "rsync terminal states publish and close"
    When  the implementation satisfies: SyncCompleted or SessionFailed arrives
    Then  the observable contract holds: proved by crate::application::rsync_sync::tests::sync_completed_publishes_then_closes_sync
    And   the observable contract holds: proved by crate::application::rsync_sync::tests::session_failed_publishes_then_closes_sync

  Scenario: FR-010 auto_close and lease are enforced
    Given the feature specification mandates "auto_close and lease are enforced"
    When  the implementation satisfies: its grace or TTL elapses
    Then  the observable contract holds: proved by crate::application::subscription_admin::subscribe::tests::auto_close_lane_is_reaped_after_grace_window_sync
    And   the observable contract holds: proved by crate::application::subscription_admin::subscribe::tests::lease_lane_outlives_its_ttl_sync
    And   the observable contract holds: proved by crate::application::subscription_admin::subscribe::tests::auto_close_activity_extends_the_grace_window_sync
    And   the observable contract holds: proved by crate::application::subscription_admin::subscribe::tests::auto_close_zero_grace_closes_on_the_first_tick_sync
    And   the observable contract holds: proved by crate::application::subscription_admin::subscribe::tests::lease_zero_ttl_closes_on_the_first_tick_sync
    And   the observable contract holds: proved by crate::application::subscription_admin::subscribe::tests::manual_lane_is_never_reaped_sync
    And   the observable contract holds: proved by crate::application::subscription_admin::subscribe::tests::close_after_expiry_returns_sub_not_found_sync

  Scenario: FR-011 peer GC closes closed-peer lanes
    Given the feature specification mandates "peer GC closes closed-peer lanes"
    When  the implementation satisfies: the peer GC ticks
    Then  the observable contract holds: proved by crate::adapters::subscription::legacy::tests::gc::gc_closes_lanes_of_closed_peers_sync
    And   the observable contract holds: proved by crate::adapters::subscription::legacy::tests::gc::gc_calls_the_hexagonal_registry_sync

  Scenario: FR-012 terminal cleanup is idempotent and race-safe
    Given the feature specification mandates "terminal cleanup is idempotent and race-safe"
    When  the implementation satisfies: the race resolves
    Then  the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::resource_end::double_terminal_is_a_noop_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::resource_end::terminal_racing_open_leaves_one_live_consumer_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::resource_end::terminal_racing_close_is_idempotent_sync

  Scenario: FR-013 the end link respects P-01 and forms no cycle
    Given the feature specification mandates "the end link respects P-01 and forms no cycle"
    When  the implementation satisfies: the last consumer leaves and every external handle drops
    Then  the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::resource_end::terminal_cleanup_holds_no_strong_cycle_sync

  Scenario: FR-014 resources/read is bounded per call
    Given the feature specification mandates "resources/read is bounded per call"
    When  the implementation satisfies: resources/read runs
    Then  the observable contract holds: proved by crate::application::read_resource::tests::read_shell_is_capped_per_call_sync
    And   the observable contract holds: proved by crate::application::read_resource::tests::read_command_is_capped_per_call_sync
    And   the observable contract holds: proved by crate::application::read_resource::tests::read_forward_is_capped_per_call_sync
    And   the observable contract holds: proved by crate::infra::mcp::resource_handlers::tests::read_serial_is_capped_per_call
    And   the observable contract holds: proved by crate::infra::mcp::resource_handlers::tests::command_render_does_not_drop_bytes_counted_into_the_cursor
    And   the observable contract holds: proved by crate::infra::mcp::resource_handlers::tests::command_render_honours_the_resolved_cap

  Scenario: FR-015 cursor=auto paginates without skipping or freezing
    Given the feature specification mandates "cursor=auto paginates without skipping or freezing"
    When  the implementation satisfies: cursor=auto repeats until empty
    Then  the observable contract holds: proved by crate::application::read_resource::tests::auto_cursor_paginates_without_skip_or_freeze_sync
    And   the observable contract holds: proved by crate::application::read_resource::tests::cap_boundary_is_utf8_safe_sync

  Scenario: FR-016 truncation compensation reaches every cursor index
    Given the feature specification mandates "truncation compensation reaches every cursor index"
    When  the implementation satisfies: the reader polls with cursor=auto
    Then  the observable contract holds: proved by crate::adapters::subscription::legacy::tests::compensation::compensate_truncation_reaches_the_hexagonal_cursor_sync
    And   the observable contract holds: proved by crate::infra::mcp::resource_handlers::tests::auto_cursor_survives_a_ring_wrap
    And   the observable contract holds: proved by crate::adapters::serial::state::tests::serial_cursor_is_compensated_on_truncation

  Scenario: FR-017 the no-inline fast path allocates nothing
    Given the feature specification mandates "the no-inline fast path allocates nothing"
    When  the implementation satisfies: the producer records bytes, allocates a sequence and pokes
    Then  the observable contract holds: proved by tests/allocation_free_fast_path.rs::tests::warm_producer_paths_allocate_nothing

  Scenario: FR-018 inline bursts are coalesced
    Given the feature specification mandates "inline bursts are coalesced"
    When  the implementation satisfies: 1,000 windows arrive inside the window
    Then  the observable contract holds: proved by crate::adapters::subscription::lane_bridge::tests::inline_burst_is_coalesced_sync
    And   the observable contract holds: proved by crate::adapters::subscription::lane_bridge::tests::coalesced_fragments_keep_seq_and_cursor_monotonic_sync
    And   the observable contract holds: proved by crate::adapters::subscription::lane_bridge::tests::inline_coalesce_zero_ships_per_write_sync
    And   the observable contract holds: proved by crate::adapters::subscription::lane_bridge::tests::legacy_notify_records_the_delivered_byte_count_sync

  Scenario: FR-019 resource end removes every per-resource entry
    Given the feature specification mandates "resource end removes every per-resource entry"
    When  the implementation satisfies: the last terminal returns
    Then  the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::resource_end::resource_end_removes_every_per_resource_map_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::per_resource_maps_keep_the_sequence_and_tail_after_a_stop_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::resource_end::sub_close_removes_the_peer_cursor_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::resource_end::post_terminal_read_restarts_at_zero_sync

  Scenario: FR-020 sub_replay reaches a consumer
    Given the feature specification mandates "sub_replay reaches a consumer"
    When  the implementation satisfies: the replay runs
    Then  the observable contract holds: proved by crate::adapters::subscription::channel_mux::tests::replay_reaches_the_consumer_sync
    And   the observable contract holds: proved by crate::adapters::subscription::channel_mux::tests::no_composition_task_outlives_the_composition_sync

  Scenario: FR-021 producer buffers append and evict without full copies
    Given the feature specification mandates "producer buffers append and evict without full copies"
    When  the implementation satisfies: 8 KiB chunks are published
    Then  the observable contract holds: proved by crate::adapters::ssh::internal::chunked::tests::chunked_append_copies_only_the_new_chunk_sync
    And   the observable contract holds: proved by crate::adapters::ssh::internal::chunked::tests::chunked_eviction_keeps_the_cap_sync
    And   the observable contract holds: proved by crate::adapters::ssh::internal::shell::tests::ring_buffer::snapshot_shares_chunks_sync
    And   the observable contract holds: proved by crate::adapters::serial::state::tests::serial_flush_shares_chunks_sync

  Scenario: FR-022 buffer semantics and loom invariants are preserved
    Given the feature specification mandates "buffer semantics and loom invariants are preserved"
    When  the implementation satisfies: the loom model explores the interleavings
    Then  the observable contract holds: proved by tests/lockfree_invariants.rs::loom_chunk_append_evict_snapshot_is_consistent

  @security
  Scenario: FR-023 no wire change and the code rules hold
    Given the feature specification mandates "no wire change and the code rules hold"
    When  the implementation satisfies: make tools-export-check runs
    Then  the observable contract holds: proved by tests/sdd_subscription_stability_records.rs::the_catalogue_is_unchanged

  @security
  Scenario: FR-024 the gate is green and the corpus is current
    Given the feature specification mandates "the gate is green and the corpus is current"
    When  the implementation satisfies: the gate commands and speckit validate run
    Then  the observable contract holds: proved by tests/sdd_subscription_stability_records.rs::gate_runs_four_commands
    And   the observable contract holds: proved by tests/sdd_subscription_stability_records.rs::the_validate_result_is_recorded
