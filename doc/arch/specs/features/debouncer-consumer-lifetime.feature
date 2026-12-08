Feature: Debouncer Consumer Lifetime
  As the maintainer of the subscription surface
  I want the per-URI debouncer to follow both of its consumer kinds
  So that a lane is never orphaned by a peer and a closed lane releases its task

  # One scenario per FR of spec.md, named with the FR id so the link is
  # machine-checkable. Tags are optional and closed: `@serial` runs the
  # scenario alone, `@security` counts it into the advisory security tally,
  # and `@planned` marks a scenario whose proof does not exist yet. A step
  # outside the published vocabulary (`speckit manual --topic verify-steps`)
  # is reported unbound. Every proving test is a `#[tokio::test]` with a sync
  # `#[test]` wrapper or a `#[test]`.
  #
  # Decision provenance: the split and the boundary were decided by the
  # orchestrator under the owner's instruction and are registered for the
  # owner's review; the mechanism is the plan's decision (ADR 0008, Option A;
  # plan.md D-1).

  Scenario: FR-001 a peer-list emptiness alone does not stop the debouncer
    Given the feature specification mandates "a peer-list emptiness alone does not stop the debouncer"
    When  the implementation satisfies: the peer unsubscribes
    Then  the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::peer_unsubscribe_keeps_the_debouncer_a_lane_still_needs_sync

  Scenario: FR-002 the last lane close with no peer stops the debouncer
    Given the feature specification mandates "the last lane close with no peer stops the debouncer"
    When  the implementation satisfies: the lane is closed
    Then  the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::last_lane_close_stops_the_debouncer_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::every_open_and_close_cycle_leaves_no_task_sync

  Scenario: FR-003 the last peer unsubscribe with no lane still stops the debouncer
    Given the feature specification mandates "the last peer unsubscribe with no lane still stops the debouncer"
    When  the implementation satisfies: the peer unsubscribes
    Then  the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::last_peer_unsubscribe_without_a_lane_stops_the_debouncer_sync

  Scenario: FR-004 the three open/close races keep one debouncer per live consumer
    Given the feature specification mandates "the three open/close races keep one debouncer per live consumer"
    When  the implementation satisfies: the race resolves
    Then  the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::open_racing_last_lane_close_keeps_one_debouncer_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::resources_subscribe_racing_last_lane_close_keeps_one_debouncer_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::peer_unsubscribe_racing_sub_open_keeps_one_debouncer_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::concurrent_ensure_spawns_one_task_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::ensure_racing_stop_never_splits_the_task_from_its_waker_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::a_stop_that_holds_the_entry_makes_the_opener_rebuild_every_map_sync

  Scenario: FR-005 the registry is released after the last consumer leaves
    Given the feature specification mandates "the registry is released after the last consumer leaves"
    When  the implementation satisfies: the close path has run
    Then  the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::registry_is_released_after_the_last_consumer_leaves_sync
    And   the observable contract holds: proved by crate::adapters::subscription::lane_bridge::tests::adapter_and_bridge_are_released_after_drop_sync

  Scenario: FR-006 the production composition installs the link
    Given the feature specification mandates "the production composition installs the link"
    When  the implementation satisfies: the last lane of a URI closes with no peer
    Then  the observable contract holds: proved by crate::composition::prod::tests::production_wiring_stops_the_debouncer_when_the_last_lane_closes_sync

  @security
  Scenario: FR-007 no wire change
    Given the feature specification mandates "no wire change"
    When  the implementation satisfies: make tools-export-check runs
    Then  the observable contract holds: proved by tests/sdd_debouncer_lifetime_records.rs::the_catalogue_is_unchanged

  Scenario: FR-008 the gate is green on the repaired tree
    Given the feature specification mandates "the gate is green on the repaired tree"
    When  the implementation satisfies: the gate commands run
    Then  the observable contract holds: proved by tests/sdd_debouncer_lifetime_records.rs::gate_runs_four_commands_with_no_retries

  Scenario: FR-009 speckit validate has no feature finding
    Given the feature specification mandates "speckit validate has no feature finding"
    When  the implementation satisfies: speckit validate runs over the corpus
    Then  the observable contract holds: proved by tests/sdd_debouncer_lifetime_records.rs::the_validate_baseline_is_recorded

  Scenario: FR-010 session.md records the measured defects
    Given the feature specification mandates "session.md records the measured defects"
    When  the implementation satisfies: a reader opens session.md
    Then  the observable contract holds: proved by tests/sdd_debouncer_lifetime_records.rs::session_records_every_measured_defect_with_its_file_line

  Scenario: FR-012 a registry without a presence query keeps the peer-list semantics
    Given the feature specification mandates "a registry without a presence query keeps the peer-list semantics"
    When  the implementation satisfies: ensure_for_uri runs
    Then  the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::ensure_without_a_presence_query_keeps_the_task_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::peer_unsubscribe_without_a_presence_query_stops_the_task_sync

  Scenario: FR-013 the two non-debouncer per-resource maps survive a stop
    Given the feature specification mandates "the two non-debouncer per-resource maps survive a stop"
    When  the implementation satisfies: the tasks are stopped
    Then  the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::per_resource_maps_keep_the_sequence_and_tail_after_a_stop_sync

  Scenario: FR-014 bytes written while no task exists are delivered on the next wakeup
    Given the feature specification mandates "bytes written while no task exists are delivered on the next wakeup"
    When  the implementation satisfies: a consumer opens and pokes
    Then  the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::bytes_written_before_a_debouncer_exists_are_delivered_by_the_next_wakeup_sync
    And   the observable contract holds: proved by crate::adapters::subscription::memory_registry::tests::forward_tail_survives_without_a_task_sync

  Scenario: FR-011 the stop decision exists once and the code rules hold
    Given the feature specification mandates "the stop decision exists once and the code rules hold"
    When  the implementation satisfies: it is searched
    Then  the observable contract holds: proved by tests/sdd_debouncer_lifetime_records.rs::the_stop_decision_exists_once
