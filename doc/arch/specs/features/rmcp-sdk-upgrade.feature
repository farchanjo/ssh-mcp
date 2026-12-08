Feature: Rmcp Sdk Upgrade
  As the maintainer of the MCP transport
  I want the MCP SDK on a release without a published advisory
  So that an unbounded HTTP response body is not reachable from the network

  # One scenario per FR of spec.md, named with the FR id so the link is
  # machine-checkable. Tags are optional and closed: `@serial` runs the
  # scenario alone, `@security` counts it into the advisory security tally,
  # and `@planned` marks a scenario whose proof does not exist yet, because the
  # test that proves it belongs to the implement phase. A step outside the
  # published vocabulary (`speckit manual --topic verify-steps`) is reported
  # unbound.

  Scenario: FR-001 The manifest and the lock resolve rmcp 3.x at or above 3.11.0
    Given the feature specification mandates "the manifest and the lock resolve rmcp 3.x at or above 3.11.0"
    When  the implementation satisfies: the manifest is moved to the 3.x line at or above 3.11.0
    Then  the observable contract holds: proved by tests/sdd_rmcp_sdk_records.rs::manifest_and_lock_resolve_rmcp_3_11_or_later

  @security
  Scenario: FR-002 cargo audit reports no vulnerability on the resolved set
    Given the feature specification mandates "cargo audit reports no vulnerability on the resolved set"
    When  the implementation satisfies: cargo audit reads Cargo.lock
    Then  the observable contract holds: proved by tests/sdd_rmcp_sdk_records.rs::lock_has_no_vulnerable_transport_version_and_keeps_the_chrono_warning

  Scenario: FR-003 The crate compiles with the three error classes adapted
    Given the feature specification mandates "the crate compiles with the three error classes adapted"
    When  the implementation satisfies: cargo check --all-features --all-targets runs
    Then  the observable contract holds: proved by tests/sdd_rmcp_sdk_records.rs::the_three_adapted_error_classes_are_in_the_source

  @security
  Scenario: FR-004 A 2026-07-28 discover client is refused with the supported list
    Given the feature specification mandates "a 2026-07-28 discover client is refused with the supported list"
    When  the implementation satisfies: server/discover answers -32022 with {requested, supported}
    Then  the observable contract holds: proved by tests/v7_protocol_negotiation.rs::discover_without_initialize_is_refused_with_unsupported_version
    And   the observable contract holds: proved by tests/v7_protocol_http.rs::discover_without_initialize_is_refused_with_unsupported_version

  @security
  Scenario: FR-005 The HTTP transport keeps protocol-level sessions
    Given the feature specification mandates "the HTTP transport keeps protocol-level sessions"
    When  the implementation satisfies: initialize returns Mcp-Session-Id, the session is served and a made-up id is refused
    Then  the observable contract holds: proved by tests/v7_protocol_http.rs::a_returned_session_is_served_and_a_made_up_id_is_refused

  Scenario: FR-006 The protocol ceiling is 2025-11-25 and answers are fixed per revision
    Given the feature specification mandates "the protocol ceiling is 2025-11-25 and answers are fixed per revision"
    When  the implementation satisfies: a known revision up to the ceiling answers itself and a newer or unknown one answers the ceiling
    Then  the observable contract holds: proved by tests/v7_protocol_negotiation.rs::initialize_answers_each_revision
    And   the observable contract holds: proved by tests/v7_protocol_http.rs::initialize_answers_each_revision_and_returns_a_session
    And   the observable contract holds: proved by crate::infra::mcp::tool_router::tests::supported_versions_stop_at_2025_11_25
    And   the observable contract holds: proved by crate::infra::mcp::tool_router::tests::a_newer_client_is_negotiated_down_to_2025_11_25
    And   the observable contract holds: proved by crate::embed::duplex_transport::tests::embed_client_info_names_the_embedded_revision
    And   the observable contract holds: proved by crate::embed::event_mux::tests::inline_push_translation::default_client_reports_the_embedded_revision

  Scenario: FR-007 One output block and one disconnect response render exactly as before
    Given the feature specification mandates "one output block and one disconnect response render exactly as before"
    When  the implementation satisfies: the output block render and the disconnect response render are unchanged
    Then  the observable contract holds: proved by crate::infra::mcp::helpers::output::tests::render_output_block_with_content
    And   the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block

  Scenario: FR-007 The tools, resources and prompts capabilities are still advertised
    Given the feature specification mandates "the tools, resources and prompts capabilities are still advertised"
    When  the implementation satisfies: the capability set still carries tools, resources and prompts
    Then  the observable contract holds: proved by crate::infra::mcp::tool_router::tests::server_capabilities_still_advertises_tools_and_resources
    And   the observable contract holds: proved by crate::infra::mcp::tool_router::tests::server_capabilities_keeps_prompts_capability

  Scenario: FR-007 The whole catalogue, initialize result and push surface are unchanged
    Given the feature specification mandates "the whole catalogue, initialize result and push surface are unchanged"
    When  the implementation satisfies: make tools-export-check runs and the push suites run
    Then  the observable contract holds: proved by tests/sdd_rmcp_sdk_records.rs::the_catalogue_keeps_all_39_tools
    And   the observable contract holds: proved by tests/sdd_rmcp_sdk_records.rs::the_initialize_result_keeps_its_capabilities_and_identity

  Scenario: FR-008 No deprecated SDK API remains and no lint is silenced
    Given the feature specification mandates "no deprecated SDK API remains and no lint is silenced"
    When  the implementation satisfies: the gate compiles the crate with clippy -D warnings
    Then  the observable contract holds: proved by tests/sdd_rmcp_sdk_records.rs::no_deprecated_sdk_alias_survives_and_no_lint_is_silenced

  Scenario: FR-009 The project gate is green on the new library
    Given the feature specification mandates "the project gate is green on the new library"
    When  the implementation satisfies: the four gate commands run
    Then  the observable contract holds: proved by tests/sdd_rmcp_sdk_records.rs::gate_runs_four_commands_with_no_retries

  Scenario: FR-010 The no-default-features build compiles
    Given the feature specification mandates "the no-default-features build compiles"
    When  the implementation satisfies: cargo build --no-default-features runs
    Then  the observable contract holds: proved by tests/sdd_rmcp_sdk_records.rs::the_no_default_features_build_keeps_the_port_forward_gate

  Scenario: FR-011 A test proves the protocol answer, the session and the Host list
    Given the feature specification mandates "a test proves the protocol answer, the session and the Host list"
    When  the implementation satisfies: the stdio and HTTP tests assert the answers, the session and the Host list
    Then  the observable contract holds: proved by tests/v7_protocol_negotiation.rs::initialize_answers_each_revision
    And   the observable contract holds: proved by tests/v7_protocol_http.rs::initialize_answers_each_revision_and_returns_a_session
    And   the observable contract holds: proved by tests/v7_protocol_http.rs::a_non_loopback_host_is_refused_and_a_loopback_host_is_served

  Scenario: FR-012 The push tests pass with their assertions unchanged
    Given the feature specification mandates "the push tests pass with their assertions unchanged"
    When  the implementation satisfies: tests/v5_smoke.rs, tests/chaos_inline_push.rs, tests/property_inline_push.rs and tests/v5_daemon_smoke.rs run
    Then  the observable contract holds: proved by tests/sdd_rmcp_sdk_records.rs::the_push_suites_and_their_tests_still_exist

  Scenario: FR-013 The Python suites pass
    Given the feature specification mandates "the Python suites pass"
    When  the implementation satisfies: the HTTP, transfer-progress, rsync HTTP, subscriptions and idempotency suites run under pytest
    Then  the observable contract holds: proved by tests/sdd_rmcp_sdk_records.rs::the_five_python_suites_exist

  Scenario: FR-014 speckit validate adds no finding to the baseline
    Given the feature specification mandates "speckit validate adds no finding to the baseline"
    When  the implementation satisfies: speckit validate runs over the corpus
    Then  the observable contract holds: proved by tests/sdd_rmcp_sdk_records.rs::the_validate_baseline_is_recorded

  Scenario: FR-015 The change is recorded and false version statements are corrected
    Given the feature specification mandates "the change is recorded and false version statements are corrected"
    When  the implementation satisfies: a reader opens CHANGELOG.md, docs/MIGRATION.md, entry TM-021 or session.md
    Then  the observable contract holds: proved by tests/sdd_rmcp_sdk_records.rs::changelog_migration_tm021_and_session_record_the_move

  Scenario: FR-016 No newer surface is added
    Given the feature specification mandates "no newer surface is added"
    When  the implementation satisfies: the feature is inspected for newer surfaces
    Then  the observable contract holds: proved by tests/sdd_rmcp_sdk_records.rs::no_newer_protocol_surface_is_implemented
