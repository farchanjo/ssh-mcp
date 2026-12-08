Feature: Apply ADR 0013 To Getter-Setter Names And Flatten Nesting
  As a reader of the renamed methods and the flattened blocks
  I want noun names and shallow control flow
  So that the value is named and the happy path reads once

  # One scenario per FR of spec.md. Policy: ADR 0013; program: ADR 0015.

  Scenario: FR-001 commit the census
    Given the feature specification mandates "commit the census"
    When  the implementation satisfies: every site has a decision
    Then  the observable contract holds: proved by crate::domain::rsync::tests::record_file_deleted_increments_counter

  Scenario: FR-002 rename the getter-setter sites
    Given the feature specification mandates "rename the getter-setter sites"
    When  the implementation satisfies: the rmcp methods stay and citations move
    Then  the observable contract holds: proved by crate::adapters::capability::registry::tests::forget_peer_removes_state

  Scenario: FR-003 flatten the nesting sites
    Given the feature specification mandates "flatten the nesting sites"
    When  the implementation satisfies: the helper stays private
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block

  @security
  Scenario: FR-004 full proof
    Given the feature specification mandates "full proof"
    When  the implementation satisfies: every command is green, getter-setter is 28 -> 2 and nesting-depth 25 -> 0, and no retired rule rose
    Then  the observable contract holds: proved by crate::ports::config::tests::stub_config_round_trip
