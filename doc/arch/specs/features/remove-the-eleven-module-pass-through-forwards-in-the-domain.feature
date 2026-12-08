Feature: Remove The Eleven Module Pass Through Forwards In The Domain
  As a maintainer of the rsync and session domain types and the flight guard
  I want the forwarding methods inlined or given one decision
  So that each call path carries meaning and module.pass-through retires

  # One scenario per FR of spec.md, named with the FR id so the link is
  # machine-checkable. Program context:
  # doc/arch/quality/code-quality-roadmap.md (F-03a). ADR 0015 forbids a new
  # suppression.

  Scenario: FR-001 inline the RsyncSession forwards
    Given the feature specification mandates "inline the RsyncSession forwards"
    When  the implementation satisfies: plan_totals owns the stores and record owns the increments
    Then  the observable contract holds: proved by crate::domain::rsync::tests::with_files_and_bytes_total_publishes_to_snapshot
    And   the observable contract holds: proved by crate::domain::rsync::tests::record_file_done_accumulates_bytes_and_files

  Scenario: FR-002 one SessionEntity health method
    Given the feature specification mandates "one SessionEntity health method"
    When  the implementation satisfies: one health_probe writes both probe fields
    Then  the observable contract holds: proved by crate::domain::session::tests::set_last_health_check_overwrites_in_place
    And   the observable contract holds: proved by crate::domain::session::tests::set_healthy_overwrites_in_place

  Scenario: FR-003 one FlightLeader publish
    Given the feature specification mandates "one FlightLeader publish"
    When  the implementation satisfies: one publish routes success and failure and Drop still cancels
    Then  the observable contract holds: proved by crate::adapters::connect_flight::tests::leader_publishes_session_to_a_waiting_follower
    And   the observable contract holds: proved by crate::adapters::connect_flight::tests::leader_publishes_error_to_every_follower

  @security
  Scenario: FR-004 no behavior or wire change and no new suppression
    Given the feature specification mandates "no behavior or wire change and no new suppression"
    When  the implementation satisfies: the render test is green and tools-export-check has no diff
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block

  Scenario: FR-005 the recurrence item retires
    Given the feature specification mandates "the recurrence item retires"
    When  the implementation satisfies: the eight owned sites are zero on two runs, the three residual sites remain for F-03b, and retired rules stay zero
    Then  the observable contract holds: proved by crate::domain::rsync::tests::record_file_deleted_increments_counter
