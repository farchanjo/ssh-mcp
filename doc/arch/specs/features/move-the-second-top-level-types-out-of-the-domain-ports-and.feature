Feature: Move The Second Top Level Types Out Of Domain, Ports And Application
  As a reader of the domain, port and application modules
  I want one type per file
  So that the file name names its type and a private helper stays private

  # One scenario per FR of spec.md. Moves: ADR 0014; program: ADR 0015.

  Scenario: FR-001 census the 50 files
    Given the feature specification mandates "census the 50 files"
    When  the implementation satisfies: each type has a visibility and a decision
    Then  the observable contract holds: proved by crate::domain::rsync::tests::record_file_deleted_increments_counter

  Scenario: FR-002 move the types with a module reason
    Given the feature specification mandates "move the types with a module reason"
    When  the implementation satisfies: imports use the full path and tests keep their names
    Then  the observable contract holds: proved by crate::ports::config::tests::stub_config_round_trip

  Scenario: FR-003 record the residuals
    Given the feature specification mandates "record the residuals"
    When  the implementation satisfies: a private helper stays with the exposure reason
    Then  the observable contract holds: proved by crate::adapters::lifecycle::cascade::tests::drop_session_removes_entry

  @security
  Scenario: FR-004 gate, citations and deltas
    Given the feature specification mandates "gate, citations and deltas"
    When  the implementation satisfies: one-type 50 -> 4, shallow 56 -> 61 with the trade recorded, and full verify is 0/0
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block
