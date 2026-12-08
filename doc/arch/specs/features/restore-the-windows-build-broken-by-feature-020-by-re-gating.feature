Feature: Restore The Windows Build Broken By Feature 020
  As a Windows contributor
  I want the unix-only items gated again
  So that the crate compiles and lints on Windows with unix behavior unchanged

  # One scenario per FR of spec.md. No ADR; auth cfg needs the MAINTAINERS note.

  Scenario: FR-001 restore the cfg gates
    Given the feature specification mandates "restore the cfg gates"
    When  the implementation satisfies: the nine sites carry the right gates
    Then  the observable contract holds: proved by crate::adapters::lifecycle::cascade::tests::drop_session_removes_entry

  Scenario: FR-002 fix the six Windows-only lints
    Given the feature specification mandates "fix the six Windows-only lints"
    When  the implementation satisfies: no new suppression is needed
    Then  the observable contract holds: proved by crate::adapters::capability::registry::tests::forget_peer_removes_state

  Scenario: FR-003 prove both platforms
    Given the feature specification mandates "prove both platforms"
    When  the implementation satisfies: Windows type-check and Linux gates are green
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block

  @security
  Scenario: FR-004 CI
    Given the feature specification mandates "CI"
    When  the implementation satisfies: the Windows job resolves python3
    Then  the observable contract holds: proved by crate::ports::config::tests::stub_config_round_trip
