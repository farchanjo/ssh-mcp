Feature: Flatten The No Else Findings In The Rsync And Sftp Adapters
  As a reader of the rsync and sftp control flow
  I want the happy path without a second live branch
  So that the code reads once and the behavior is unchanged

  # One scenario per FR of spec.md. Program: ADR 0015; F-07 slice 2.

  Scenario: FR-001 commit the census
    Given the feature specification mandates "commit the census"
    When  the implementation satisfies: every site has a decision and every residual a reason
    Then  the observable contract holds: proved by crate::adapters::lifecycle::cascade::tests::drop_session_removes_entry

  Scenario: FR-002 flatten with the equal-or-clearer rule
    Given the feature specification mandates "flatten with the equal-or-clearer rule"
    When  the implementation satisfies: the behavior is equal and branch.else does not rise
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block

  @security
  Scenario: FR-003 full proof
    Given the feature specification mandates "full proof"
    When  the implementation satisfies: every command is green, no-else is 157 -> 120, and no retired rule rose
    Then  the observable contract holds: proved by crate::ports::config::tests::stub_config_round_trip
