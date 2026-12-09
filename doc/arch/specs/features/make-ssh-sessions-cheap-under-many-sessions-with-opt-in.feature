Feature: Make Ssh Sessions Cheap Under Many Sessions With Opt In
  As an orchestrator with many sessions
  I want opt-in summary and probe flags
  So that a count is cheap and the default reply is unchanged

  # One scenario per FR of spec.md. ADR 0022 decides the shape.

  Scenario: FR-001 summary arg
    Given the feature specification mandates "summary arg"
    When  the implementation satisfies: summary renders SSH_SESSIONS: OK / TOTAL / NEXT under 500 B and the default snapshot is unchanged
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::summary_render_groups_sessions_under_500_bytes_at_n_100

  Scenario: FR-002 probe arg
    Given the feature specification mandates "probe arg"
    When  the implementation satisfies: probe=false skips the probe, healthy is null and each line says health: unknown
    Then  the observable contract holds: proved by crate::application::list_sessions::tests::probe_false_never_calls_health_check_sync

  Scenario: FR-003 catalogue and docs
    Given the feature specification mandates "catalogue and docs"
    When  the implementation satisfies: the catalogue, API and migration docs carry the flags and a Python test covers them
    Then  the observable contract holds: proved by crate::infra::mcp::args::connection::tests::ssh_list_sessions_schema_emits_flag_defaults

  @security
  Scenario: FR-004 gate
    Given the feature specification mandates "gate"
    When  the implementation satisfies: the gate and full verify are green
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::summary_render_groups_sessions_under_500_bytes_at_n_100
