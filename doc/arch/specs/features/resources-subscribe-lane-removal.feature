Feature: Resources Subscribe Lane Removal
  As the maintainer of the subscription surface
  I want resources/subscribe to stop opening a lane
  So that a legacy subscription costs one entry and no lane, and the lifecycle balances

  # One scenario per FR of spec.md, named with the FR id so the link is
  # machine-checkable. Tags are optional and closed: `@serial` runs the
  # scenario alone, `@security` counts it into the advisory security tally,
  # and `@planned` marks a scenario whose proof does not exist yet. A step
  # outside the published vocabulary (`speckit manual --topic verify-steps`)
  # is reported unbound. A scenario cites a test only when the test proves its
  # Then; every proving test here is a `#[tokio::test]` with a sync `#[test]`
  # wrapper.
  #
  # Decision provenance: design 2 was chosen by the orchestrator under the
  # owner's instruction to proceed and is recorded in ADR 0006 for the owner's
  # review.

  Scenario: FR-001 resources/subscribe opens no lane
    Given the feature specification mandates "resources/subscribe opens no lane"
    When  the implementation satisfies: resources/subscribe runs
    Then  the observable contract holds: proved by crate::application::subscribe_resource::tests::resources_subscribe_records_no_lane_and_delivers_once_sync

  Scenario: FR-002 resources/unsubscribe removes the registry entry
    Given the feature specification mandates "resources/unsubscribe removes the registry entry"
    When  the implementation satisfies: resources/unsubscribe runs
    Then  the observable contract holds: proved by crate::application::unsubscribe_resource::tests::resources_unsubscribe_removes_the_registry_entry_sync

  Scenario: FR-002 resources/unsubscribe leaves a sub_open lane open
    Given the feature specification mandates "resources/unsubscribe leaves a sub_open lane open"
    When  the implementation satisfies: resources/unsubscribe runs for the same URI
    Then  the observable contract holds: proved by crate::application::unsubscribe_resource::tests::resources_unsubscribe_leaves_a_sub_open_lane_open_sync

  Scenario: FR-003 a repeated subscribe counts once in the lifecycle
    Given the feature specification mandates "a repeated subscribe counts once in the lifecycle"
    When  the implementation satisfies: resources/unsubscribe runs once
    Then  the observable contract holds: proved by crate::application::subscribe_resource::tests::repeated_resources_subscribe_counts_once_in_the_lifecycle_sync

  Scenario: FR-004 a failed subscribe leaves nothing behind
    Given the feature specification mandates "a failed subscribe leaves nothing behind"
    When  the implementation satisfies: resources/subscribe runs
    Then  the observable contract holds: proved by crate::application::subscribe_resource::tests::lifecycle_refusal_leaves_no_registry_entry_and_no_delivery_sync

  Scenario: FR-005 the feature-005 residual ends
    Given the feature specification mandates "the feature-005 residual ends"
    When  the implementation satisfies: sub_list runs
    Then  the observable contract holds: proved by crate::application::subscribe_resource::tests::resources_subscribe_records_no_lane_and_delivers_once_sync

  Scenario: FR-006 the false documents state the truth
    Given the feature specification mandates "the false documents state the truth"
    When  the implementation satisfies: a reader opens them
    Then  the observable contract holds: proved by tests/sdd_resources_subscribe_records.rs::no_document_gives_the_legacy_method_a_lane_or_a_sub_id

  @security
  Scenario: FR-007 no wire change
    Given the feature specification mandates "no wire change"
    When  the implementation satisfies: make tools-export-check runs
    Then  the observable contract holds: proved by tests/v4_smoke.rs::tests::prod_server_exposes_full_tool_surface

  Scenario: FR-008 the gate is green on the repaired tree
    Given the feature specification mandates "the gate is green on the repaired tree"
    When  the implementation satisfies: the gate commands run
    Then  the observable contract holds: proved by tests/sdd_resources_subscribe_records.rs::gate_runs_four_commands

  Scenario: FR-009 speckit validate adds no finding to the baseline
    Given the feature specification mandates "speckit validate adds no finding to the baseline"
    When  the implementation satisfies: speckit validate runs over the corpus
    Then  the observable contract holds: proved by tests/sdd_resources_subscribe_records.rs::the_validate_baseline_is_recorded

  Scenario: FR-010 the two out-of-scope defects are recorded
    Given the feature specification mandates "the two out-of-scope defects are recorded"
    When  the implementation satisfies: a reader opens session.md
    Then  the observable contract holds: proved by tests/sdd_resources_subscribe_records.rs::session_records_the_two_out_of_scope_defects_with_their_patch_path

  Scenario: FR-011 more than 16 subscribe/unsubscribe cycles on one URI succeed
    Given the feature specification mandates "more than 16 subscribe/unsubscribe cycles on one URI succeed"
    When  the implementation satisfies: 17 subscribe/unsubscribe cycles run
    Then  the observable contract holds: proved by crate::application::subscribe_resource::tests::seventeenth_resources_subscribe_with_interleaved_unsubscribe_succeeds_sync
