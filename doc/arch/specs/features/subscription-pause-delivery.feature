Feature: Subscription Pause Delivery
  As the maintainer of the subscription lane surface
  I want sub_pause to gate delivery on the lane it names
  So that a paused lane stops receiving and a resume loses no byte

  # One scenario per FR of spec.md, named with the FR id so the link is
  # machine-checkable. Tags are optional and closed: `@serial` runs the
  # scenario alone, `@security` counts it into the advisory security tally,
  # and `@planned` marks a scenario whose proof does not exist yet. A step
  # outside the published vocabulary (`speckit manual --topic verify-steps`)
  # is reported unbound. A scenario cites a test only when the test proves its
  # Then; every proving test here is a `#[tokio::test]` with a sync `#[test]`
  # wrapper or a `#[test]`.
  #
  # Decision provenance: every decision here was taken in this session on the
  # owner's instruction to carry the whole update plan forward, and it is
  # recorded for the owner's review.

  Scenario: FR-001 a pause stops both delivery methods for that lane
    Given the feature specification mandates "a pause stops both delivery methods for that lane"
    When  the implementation satisfies: the lane is paused and a write reaches its URI
    Then  the observable contract holds: proved by crate::adapters::subscription::lane_bridge::tests::paused_lane_receives_no_delivery_until_resume_sync
    And   the observable contract holds: proved by crate::adapters::subscription::lane_bridge::tests::paused_lane_inline_only_path_is_gated_sync
    And   the observable contract holds: proved by crate::adapters::subscription::lane_bridge::tests::paused_lane_enqueues_no_inline_dispatch_sync
    And   the observable contract holds: proved by crate::adapters::subscription::lane_bridge::tests::queued_inline_bytes_are_dropped_when_the_lane_is_paused_sync

  Scenario: FR-002 a resume emits exactly one catch-up notification
    Given the feature specification mandates "a resume emits exactly one catch-up notification"
    When  the implementation satisfies: sub_resume runs
    Then  the observable contract holds: proved by crate::adapters::subscription::lane_bridge::tests::resume_after_a_quiet_pause_sends_exactly_one_notification_sync
    And   the observable contract holds: proved by crate::adapters::subscription::lane_bridge::tests::resume_of_a_running_lane_sends_no_extra_notification_sync

  Scenario: FR-003 inline seq and cursor stay absolute across the pause
    Given the feature specification mandates "inline seq and cursor stay absolute across the pause"
    When  the implementation satisfies: 4 more bytes are produced after resume
    Then  the observable contract holds: proved by crate::adapters::subscription::lane_bridge::tests::paused_inline_lane_keeps_cursor_and_seq_monotonic_across_the_gap_sync

  Scenario: FR-004 another lane and another peer keep delivering
    Given the feature specification mandates "another lane and another peer keep delivering"
    When  the implementation satisfies: one is paused and the URI is fanned out
    Then  the observable contract holds: proved by crate::adapters::subscription::lane_bridge::tests::pause_does_not_gate_another_lane_on_the_same_uri_sync

  Scenario: FR-005 the edge cases keep today's outcome
    Given the feature specification mandates "the edge cases keep today's outcome"
    When  the implementation satisfies: the pause and resume tools run
    Then  the observable contract holds: proved by crate::adapters::subscription::lane_bridge::tests::pause_unknown_lane_returns_sub_not_found_sync
    And   the observable contract holds: proved by crate::adapters::subscription::lane_bridge::tests::resume_of_a_lane_closed_while_paused_returns_sub_not_found_sync
    And   the observable contract holds: proved by crate::adapters::subscription::subscriber_lane::tests::pause_resume_round_trip_sync

  Scenario: FR-006 sub_list renders the paused flag
    Given the feature specification mandates "sub_list renders the paused flag"
    When  the implementation satisfies: a paused summary and a running summary are rendered
    Then  the observable contract holds: proved by crate::infra::mcp::render::subscription::tests::list_render_emits_one_line_per_summary

  @security
  Scenario: FR-007 no wire change to the pause and resume responses
    Given the feature specification mandates "no wire change to the pause and resume responses"
    When  the implementation satisfies: both toggle responses render their state label and structured twin
    Then  the observable contract holds: proved by crate::infra::mcp::render::subscription::tests::pause_resume_renders_distinct_state_labels

  Scenario: FR-008 the gate is green on the repaired tree
    Given the feature specification mandates "the gate is green on the repaired tree"
    When  the implementation satisfies: the gate commands run
    Then  the observable contract holds: proved by tests/sdd_subscription_pause_records.rs::gate_runs_four_commands_with_no_retries

  Scenario: FR-009 the change is recorded and the five sentences are corrected
    Given the feature specification mandates "the change is recorded and the five sentences are corrected"
    When  the implementation satisfies: a reader opens CHANGELOG.md, docs/MIGRATION.md or session.md
    Then  the observable contract holds: proved by tests/sdd_subscription_pause_records.rs::changelog_migration_and_session_carry_the_record
    And   the observable contract holds: proved by tests/sdd_subscription_pause_records.rs::the_pause_and_resume_sentences_read_the_new_way
    And   the observable contract holds: proved by tests/sdd_subscription_pause_records.rs::api_names_sub_open_as_the_gated_path_and_the_inline_gap

  Scenario: FR-010 speckit validate adds no finding to the baseline
    Given the feature specification mandates "speckit validate adds no finding to the baseline"
    When  the implementation satisfies: speckit validate runs over the corpus
    Then  the observable contract holds: proved by tests/sdd_subscription_pause_records.rs::the_validate_baseline_is_recorded

  Scenario: FR-011 the resources/subscribe lane is a pinned residual
    Given the feature specification mandates "the resources/subscribe lane is a pinned residual"
    When  the implementation satisfies: the lane is paused and a byte-threshold flush fires
    Then  the observable contract holds: proved by crate::application::subscribe_resource::tests::resources_subscribe_records_no_lane_and_delivers_once_sync
