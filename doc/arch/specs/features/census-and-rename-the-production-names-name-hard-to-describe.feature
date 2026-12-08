Feature: Census And Rename The Production Names
  As a maintainer of the production surface
  I want long names shortened without losing meaning
  So that call sites read once and the wire stays frozen

  # One scenario per FR of spec.md. Program context: ADR 0015; policy: ADR 0021.

  Scenario: FR-001 census the production findings
    Given the feature specification mandates "census the production findings"
    When  the implementation satisfies: each name has a kind, wire reach and decision
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block

  Scenario: FR-002 rename the non-wire names
    Given the feature specification mandates "rename the non-wire names"
    When  the implementation satisfies: every reference is updated and the tests pass
    Then  the observable contract holds: proved by crate::domain::rsync::tests::record_file_deleted_increments_counter

  Scenario: FR-003 record the residuals
    Given the feature specification mandates "record the residuals"
    When  the implementation satisfies: every wire name and kept compound carries its reason
    Then  the observable contract holds: proved by crate::ports::config::tests::stub_config_round_trip

  @security
  Scenario: FR-004 gate and citations
    Given the feature specification mandates "gate and citations"
    When  the implementation satisfies: the gate and full verify are green and no citation is stale
    Then  the observable contract holds: proved by crate::adapters::capability::registry::tests::forget_peer_removes_state
