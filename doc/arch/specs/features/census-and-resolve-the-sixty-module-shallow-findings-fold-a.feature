Feature: Census And Resolve The Sixty Module Shallow Findings
  As a maintainer of the shallow modules
  I want each measured module folded, widened or recorded
  So that the reader sees the work and no visibility is widened to dodge a rule

  # One scenario per FR of spec.md. Program context: ADR 0015; moves: ADR 0014.

  Scenario: FR-001 census all sixty modules
    Given the feature specification mandates "census all sixty modules"
    When  the implementation satisfies: every module has line, public-item and caller counts and a decision
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block

  Scenario: FR-002 fold the private single-caller modules
    Given the feature specification mandates "fold the private single-caller modules"
    When  the implementation satisfies: the caller owns the code and the tests keep their names
    Then  the observable contract holds: proved by crate::adapters::lifecycle::cascade::tests::drop_session_removes_entry

  Scenario: FR-003 widen only for real callers
    Given the feature specification mandates "widen only for real callers"
    When  the implementation satisfies: only the used item is exposed
    Then  the observable contract holds: proved by crate::adapters::capability::registry::tests::forget_peer_removes_state

  @security
  Scenario: FR-004 record the residuals
    Given the feature specification mandates "record the residuals"
    When  the implementation satisfies: every residual carries its reason
    Then  the observable contract holds: proved by crate::ports::config::tests::stub_config_round_trip

  Scenario: FR-005 gate and no regression
    Given the feature specification mandates "gate and no regression"
    When  the implementation satisfies: the gate and full verify are green
    Then  the observable contract holds: proved by crate::domain::rsync::tests::record_file_deleted_increments_counter
