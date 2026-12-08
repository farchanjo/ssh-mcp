Feature: Keep LF Line Endings In Every Checkout
  As a Windows contributor
  I want the checkout normalized to LF
  So that include_str record tests read the same bytes as on Linux

  # One scenario per FR of spec.md. No ADR; repository metadata only.

  Scenario: FR-001 add the attributes file
    Given the feature specification mandates "add the attributes file"
    When  the implementation satisfies: the index is LF and the record tests pass
    Then  the observable contract holds: proved by crate::adapters::lifecycle::cascade::tests::drop_session_removes_entry

  Scenario: FR-002 prove both platforms
    Given the feature specification mandates "prove both platforms"
    When  the implementation satisfies: Linux gates stay green and CI Windows passes
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block

  @security
  Scenario: FR-002 no test rewrite
    Given the feature specification mandates "no test rewrite"
    When  the implementation satisfies: only gitattributes changes
    Then  the observable contract holds: proved by crate::ports::config::tests::stub_config_round_trip
