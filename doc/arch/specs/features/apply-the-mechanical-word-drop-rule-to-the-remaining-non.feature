Feature: Apply The Mechanical Word Drop Rule To The Remaining Non-Adapter Tests
  As a maintainer of the application, embed, infra and composition tests
  I want the fixed filler-word rule applied
  So that the last test names shorten predictably

  # One scenario per FR of spec.md. Rule: 018 plan and the roadmap.

  Scenario: FR-001 census and checker
    Given the feature specification mandates "census and checker"
    When  the implementation satisfies: every name has a decision and the checker reports zero violations
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block

  Scenario: FR-002 apply the mechanical renames
    Given the feature specification mandates "apply the mechanical renames"
    When  the implementation satisfies: the body is identical and its citations move
    Then  the observable contract holds: proved by crate::application::read_resource::tests::read_shell_is_capped_per_call_sync

  Scenario: FR-003 record residuals and prove the gate
    Given the feature specification mandates "record residuals and prove the gate"
    When  the implementation satisfies: the gate and full verify are green
    Then  the observable contract holds: proved by crate::adapters::capability::registry::tests::forget_peer_removes_state

  @security
  Scenario: FR-003 no new suppression
    Given the feature specification mandates "no new suppression"
    When  the implementation satisfies: no `#[allow]`/`#[expect]` is added
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block
