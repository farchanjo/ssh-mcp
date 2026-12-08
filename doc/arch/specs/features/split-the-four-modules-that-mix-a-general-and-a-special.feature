Feature: Split The Four Modules That Mix A General And A Special
  As a maintainer of the lifecycle, notifier, SSH and subscription slices
  I want each general mechanism and its specific purpose in separate files
  So that a change reads in one purpose and the recurrence item retires

  # One scenario per FR of spec.md, named with the FR id so the link is
  # machine-checkable. The program context is
  # doc/arch/quality/code-quality-roadmap.md (F-02); ADR 0014 governs the
  # moves and ADR 0015 forbids a new suppression.

  Scenario: FR-001 split the leak watcher from the alert vocabulary
    Given the feature specification mandates "split the leak watcher from the alert vocabulary"
    When  the implementation satisfies: the alert types live in leak_risk.rs and the watcher stays in leak_watcher.rs
    Then  the observable contract holds: proved by crate::adapters::lifecycle::leak_watcher::tests::classify_returns_warn_when_owned_past_threshold
    And   the observable contract holds: proved by crate::adapters::lifecycle::leak_risk::tests::alert_canonical_uri_emits_canonical_form

  Scenario: FR-002 split the rmcp handle from the peer table
    Given the feature specification mandates "split the rmcp handle from the peer table"
    When  the implementation satisfies: the table stays in rmcp_peer.rs and the handle moves to rmcp_peer_handle.rs
    Then  the observable contract holds: proved by crate::adapters::notifier::rmcp_peer::tests::new_peer_table_starts_empty
    And   the observable contract holds: proved by crate::adapters::notifier::rmcp_peer::tests::drop_by_id_clears_both_maps

  Scenario: FR-003 split command execution from connection setup
    Given the feature specification mandates "split command execution from connection setup"
    When  the implementation satisfies: connection stays in client.rs and command I/O moves to command.rs and command_async.rs
    Then  the observable contract holds: proved by crate::adapters::ssh::internal::command::tests::deadline_covers_channel_open_and_exec
    And   the observable contract holds: proved by crate::adapters::ssh::internal::client::tests::address_parsing::test_host_with_port

  Scenario: FR-004 split the subscription use cases by purpose
    Given the feature specification mandates "split the subscription use cases by purpose"
    When  the implementation satisfies: each purpose file carries its DTOs, use case and tests
    Then  the observable contract holds: proved by crate::application::subscription_admin::subscribe::tests::subscribe_returns_sub_id_and_canonical_uri
    And   the observable contract holds: proved by crate::application::subscription_admin::query::tests::daemon_stats_aggregates_lane_counters

  @security
  Scenario: FR-005 no behavior or wire change and no new suppression
    Given the feature specification mandates "no behavior or wire change and no new suppression"
    When  the implementation satisfies: the render tests are green and tools-export-check has no diff
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block
    And   the observable contract holds: proved by crate::infra::mcp::render::connection::tests::list_sessions_render_appends_warn_line_for_each_alert

  Scenario: FR-006 the recurrence item retires
    Given the feature specification mandates "the recurrence item retires"
    When  the implementation satisfies: validate is zero for the rule on two runs and switch.type-code stays zero
    Then  the observable contract holds: proved by crate::adapters::lifecycle::leak_risk::tests::leak_risk_alert_eq_is_field_wise
