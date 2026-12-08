Feature: Split The Oversized Structs And Impl Blocks
  As a reader of the wide structs and long impl blocks
  I want a coherent extraction or a responsibility split
  So that a type is read end to end and the wire stays frozen

  # One scenario per FR of spec.md. Program: ADR 0015; wire: ADR 0011; UseCases: ADR 0012.

  Scenario: FR-001 commit the census
    Given the feature specification mandates "commit the census"
    When  the implementation satisfies: every site has a decision and every residual a class
    Then  the observable contract holds: proved by crate::adapters::lifecycle::cascade::tests::drop_session_removes_entry

  Scenario: FR-002 extract or split
    Given the feature specification mandates "extract or split"
    When  the implementation satisfies: the behavior is equal and the tests pass
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block

  @security
  Scenario: FR-003 full proof
    Given the feature specification mandates "full proof"
    When  the implementation satisfies: every command is green and no retired rule rose
    Then  the observable contract holds: proved by crate::ports::config::tests::stub_config_round_trip
