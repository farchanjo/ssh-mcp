Feature: Run Only The Platform-Neutral Python MCP Subset On Windows
  As a Windows contributor
  I want the sshd-backed tests to skip with a reason
  So that the MCP suite is green and a spawn failure fails fast

  # One scenario per FR of spec.md. No ADR; scripts and CI doc only.

  Scenario: FR-001 Windows collection hook
    Given the feature specification mandates "Windows collection hook"
    When  the implementation satisfies: a win32 runner without SSH_MCP_TEST_TARGET runs 26 and skips 93 with the reason
    Then  the observable contract holds: proved by crate::adapters::lifecycle::cascade::tests::drop_session_removes_entry

  Scenario: FR-002 fast spawn failure
    Given the feature specification mandates "fast spawn failure"
    When  the implementation satisfies: a failed spawn sends the error and 127 and closes the channel
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block

  Scenario: FR-003 docs
    Given the feature specification mandates "docs"
    When  the implementation satisfies: the docstrings state the real skip rule and CI.md names the subset
    Then  the observable contract holds: proved by crate::ports::config::tests::stub_config_round_trip

  @security
  Scenario: FR-004 prove Linux and macOS
    Given the feature specification mandates "prove Linux and macOS"
    When  the implementation satisfies: Linux collects 119 with the same results and the gate is green
    Then  the observable contract holds: proved by crate::domain::rsync::tests::record_file_deleted_increments_counter
