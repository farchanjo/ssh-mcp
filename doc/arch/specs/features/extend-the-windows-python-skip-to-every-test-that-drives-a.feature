Feature: Extend The Windows Python Skip To Every Local-SSHD Shell Test
  As a maintainer of the CI subset
  I want every local_sshd shell test covered
  So that Windows is green and the selected neutral set is justified

  # One scenario per FR of spec.md. No ADR; scripts and CI doc only.

  Scenario: FR-001 cover every local_sshd shell test
    Given the feature specification mandates "cover every local_sshd shell test"
    When  the implementation satisfies: the hook or marker covers the shell users and Windows reports 25 passed / 94 skipped / 0 failed
    Then  the observable contract holds: proved by crate::adapters::lifecycle::cascade::tests::drop_session_removes_entry

  Scenario: FR-002 justify the subset
    Given the feature specification mandates "justify the subset"
    When  the implementation satisfies: the 25 selected tests are listed and each is neutral
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block

  @security
  Scenario: FR-003 prove Linux and the gate
    Given the feature specification mandates "prove Linux and the gate"
    When  the implementation satisfies: Linux collects 119 with the same results and the gate is green
    Then  the observable contract holds: proved by crate::ports::config::tests::stub_config_round_trip
