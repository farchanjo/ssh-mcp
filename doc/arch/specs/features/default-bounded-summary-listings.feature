Feature: Default Bounded Summary Listings
  As an orchestrator that fans out over sessions, commands, lanes and ports
  I want a bounded grouped summary by default
  So that discovery costs tokens proportional to the groups, not the entries

  # One scenario per FR of spec.md. ADR 0023 decides the shape.

  Scenario: FR-001 summary defaults to true on all five tools
    Given the feature specification mandates "summary defaults to true on all five tools"
    When  the implementation satisfies: omitting the argument renders the summary and summary=false renders the old detail bytes
    Then  the observable contract holds: proved by crate::infra::mcp::args::connection::tests::summary_defaults_to_true_on_all_five_args

  Scenario: FR-002 ssh_sessions summary shape
    Given the feature specification mandates "ssh_sessions summary shape"
    When  the implementation satisfies: the reply is under 500 B at N=100 and counts by agent, host and health sum to total
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::summary_render_groups_sessions_under_500_bytes_at_n_100

  Scenario: FR-003 ssh_commands summary shape
    Given the feature specification mandates "ssh_commands summary shape"
    When  the implementation satisfies: BY_STATUS names all four statuses and counts.by_status sums to total
    Then  the observable contract holds: proved by crate::infra::mcp::render::execute::tests::commands_summary_names_all_statuses

  Scenario: FR-004 sub_list summary shape
    Given the feature specification mandates "sub_list summary shape"
    When  the implementation satisfies: BY_STATE names both states and counts.by_scheme sums to total
    Then  the observable contract holds: proved by crate::infra::mcp::render::subscription::tests::list_summary_groups_scheme_and_state

  Scenario: FR-005 serial_active summary shape
    Given the feature specification mandates "serial_active summary shape"
    When  the implementation satisfies: unlabelled ports count under (unlabelled) and counts.by_baud sums to total
    Then  the observable contract holds: proved by crate::infra::mcp::render::serial::tests::serial_active_summary_groups_baud_and_label

  Scenario: FR-006 serial_scan summary shape
    Given the feature specification mandates "serial_scan summary shape"
    When  the implementation satisfies: every path falls in exactly one family, a /dev/tty.* dial-in name counts in the cu family, and unknown paths count as other
    Then  the observable contract holds: proved by crate::infra::mcp::render::serial::tests::serial_scan_summary_groups_device_family

  Scenario: FR-007 description and parameter documentation
    Given the feature specification mandates "description and parameter documentation"
    When  the implementation satisfies: each descriptor names the default, the summary=false escape and the cost difference
    Then  the observable contract holds: proved by crate::infra::mcp::tool_router::tests::all_five_descriptions_document_summary_default

  Scenario: FR-008 documentation, catalogue and Python suites
    Given the feature specification mandates "documentation, catalogue and Python suites"
    When  the implementation satisfies: API, migration, changelog and catalogue carry the argument and the Python cases cover both modes
    Then  the observable contract holds: proved by tests/sdd_default_bounded_summary_listings.rs::docs_and_catalogue_carry_summary

  @security
  Scenario: FR-009 gate
    Given the feature specification mandates "gate"
    When  the implementation satisfies: make gates, full speckit verify and speckit validate are green with no new allowance
    Then  the observable contract holds: proved by tests/sdd_default_bounded_summary_listings.rs::snapshot_suites_stay_green
