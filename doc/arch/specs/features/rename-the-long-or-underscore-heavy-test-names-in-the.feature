Feature: Rename The Adapter Test Names
  As a maintainer of the adapter test modules
  I want long test names shortened without losing what they prove
  So that the names read once and cited names stay stable

  # One scenario per FR of spec.md. Program context: ADR 0015.

  Scenario: FR-001 census the adapter test names
    Given the feature specification mandates "census the adapter test names"
    When  the implementation satisfies: each name has a citation status and a decision
    Then  the observable contract holds: proved by crate::adapters::capability::registry::tests::forget_peer_removes_state

  Scenario: FR-002 rename the non-cited names
    Given the feature specification mandates "rename the non-cited names"
    When  the implementation satisfies: the body is identical and the test passes
    Then  the observable contract holds: proved by crate::adapters::lifecycle::cascade::tests::drop_session_removes_entry

  Scenario: FR-003 rename a cited name only on a clear win
    Given the feature specification mandates "rename a cited name only on a clear win"
    When  the implementation satisfies: every citation moves and verify is 0/0
    Then  the observable contract holds: proved by crate::domain::rsync::tests::record_file_deleted_increments_counter

  @security
  Scenario: FR-004 record the residuals and prove the gate
    Given the feature specification mandates "record the residuals and prove the gate"
    When  the implementation satisfies: the gate and full verify are green
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block
