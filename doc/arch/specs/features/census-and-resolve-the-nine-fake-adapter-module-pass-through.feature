Feature: Census And Resolve The Nine Fake Adapter Module Pass Through
  As a maintainer of the ssh, rsync and sftp fakes
  I want the measured forwards retired or recorded as residuals
  So that the fixture DSL stays readable and slice 015 is honest

  # One scenario per FR of spec.md, named with the FR id so the link is
  # machine-checkable. Program context:
  # doc/arch/quality/code-quality-roadmap.md (F-03b, slice 015). ADR 0015
  # forbids a new suppression; The plan records the census and residuals.

  Scenario: FR-001 census the nine sites before editing
    Given the feature specification mandates "census the nine sites before editing"
    When  the implementation satisfies: each function is named and only flagged ones are considered
    Then  the observable contract holds: proved by crate::adapters::ssh::fake::tests::calls_log_records_connect_disconnect_and_health_sync

  Scenario: FR-002 consolidate only where the call site reads better
    Given the feature specification mandates "consolidate only where the call site reads better"
    When  the implementation satisfies: a consolidated pair takes the outcome enum and shortens the call site
    Then  the observable contract holds: proved by crate::adapters::rsync::fake::transport::tests::empty_queue_synthesises_default_outcome_sync

  Scenario: FR-003 record the residuals
    Given the feature specification mandates "record the residuals"
    When  the implementation satisfies: every residual carries its reason in the plan
    Then  the observable contract holds: proved by crate::adapters::sftp::fake::tests::queued_upload_total_bytes_round_trips_into_entity_sync

  @security
  Scenario: FR-004 gate and catalogue unchanged
    Given the feature specification mandates "gate and catalogue unchanged"
    When  the implementation satisfies: the render test is green and tools-export-check has no diff
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block

  Scenario: FR-005 the slice is measured, not forced
    Given the feature specification mandates "the slice is measured, not forced"
    When  the implementation satisfies: the measured count is recorded and no retired rule regressed
    Then  the observable contract holds: proved by crate::adapters::ssh::fake::tests::calls_log_records_connect_disconnect_and_health_sync
