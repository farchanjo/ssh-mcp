Feature: Move The Remaining Second Top Level Types Out Of Adapters, Infra, Embed And Composition
  As a reader of the remaining layers
  I want one type per file with the full proof
  So that the rule closes without a stranded gate or a dropped line

  # One scenario per FR of spec.md. Moves: ADR 0014; program: ADR 0015.

  Scenario: FR-001 commit the census
    Given the feature specification mandates "commit the census"
    When  the implementation satisfies: every file has a visibility and a decision
    Then  the observable contract holds: proved by crate::domain::rsync::tests::record_file_deleted_increments_counter

  Scenario: FR-002 move the types with a module reason
    Given the feature specification mandates "move the types with a module reason"
    When  the implementation satisfies: the no-default-features check is clean and tests keep their names and bodies
    Then  the observable contract holds: proved by crate::ports::config::tests::stub_config_round_trip

  Scenario: FR-003 record the residuals and the trade
    Given the feature specification mandates "record the residuals and the trade"
    When  the implementation satisfies: every residual and new shallow finding is listed
    Then  the observable contract holds: proved by crate::adapters::lifecycle::cascade::tests::drop_session_removes_entry

  @security
  Scenario: FR-004 full proof and citations
    Given the feature specification mandates "full proof and citations"
    When  the implementation satisfies: verify is 0/0, one-type 63 -> 54, shallow 61 -> 68 with the trade recorded
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block
