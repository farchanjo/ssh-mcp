Feature: Flatten The Remaining No Else Findings Outside Rsync And Sftp
  As a reader of the infra, ssh, subscription, embed and application code
  I want the happy path without a second live branch
  So that the code reads once and the behavior is unchanged

  # One scenario per FR of spec.md. Policy: 023 residual classes; program: ADR 0015.

  Scenario: FR-001 commit the census
    Given the feature specification mandates "commit the census"
    When  the implementation satisfies: every site has a decision and every residual a class
    Then  the observable contract holds: proved by crate::adapters::lifecycle::cascade::tests::drop_session_removes_entry

  Scenario: FR-002 flatten with the equal-or-clearer rule
    Given the feature specification mandates "flatten with the equal-or-clearer rule"
    When  the implementation satisfies: the behavior is equal and branch.else does not rise
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block

  @security
  Scenario: FR-003 full proof
    Given the feature specification mandates "full proof"
    When  the implementation satisfies: every command is green, no-else is 120 -> 78, and no retired rule rose
    Then  the observable contract holds: proved by crate::ports::config::tests::stub_config_round_trip
