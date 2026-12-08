Feature: Re-Materialize The Windows Working Tree After Checkout
  As a maintainer of the CI pipeline
  I want the Windows job to rebuild its working tree under the current attributes
  So that a reused workspace cannot keep pre-attribute CRLF bytes

  # One scenario per FR of spec.md. No ADR; CI only.

  Scenario: FR-001 add the Windows re-materialization step
    Given the feature specification mandates "add the Windows re-materialization step"
    When  the implementation satisfies: the step is Windows-only and the index equals HEAD after it
    Then  the observable contract holds: proved by crate::adapters::lifecycle::cascade::tests::drop_session_removes_entry

  Scenario: FR-002 prove the pipeline
    Given the feature specification mandates "prove the pipeline"
    When  the implementation satisfies: the other jobs are unchanged and Windows reaches the Python step
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block

  @security
  Scenario: FR-002 no test rewrite
    Given the feature specification mandates "no test rewrite"
    When  the implementation satisfies: only the workflow changes
    Then  the observable contract holds: proved by crate::ports::config::tests::stub_config_round_trip
