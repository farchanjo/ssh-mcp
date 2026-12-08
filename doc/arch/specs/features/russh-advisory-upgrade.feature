Feature: Russh Advisory Upgrade
  As the maintainer of the SSH transport
  I want the SSH client on a release without published advisories
  So that a flaw in the transport crate is not reachable from a remote host

  # One scenario per FR of spec.md, named with the FR id so the link is
  # machine-checkable. Tags are optional and closed: `@serial` runs the
  # scenario alone, `@security` counts it into the advisory security tally,
  # and the planned tag marks a scenario whose steps do not bind yet, because
  # the test that proves it belongs to the implement phase. A step outside the
  # published vocabulary (`speckit manual --topic verify-steps`) is reported
  # unbound.

  Scenario: FR-001 The manifest and the lock resolve russh 0.65.4 and russh-sftp 4.0.0
    Given the feature specification mandates "the manifest and the lock resolve russh 0.65.4 and russh-sftp 4.0.0"
    When  the implementation satisfies: one cargo update moves the two crates
    Then  the observable contract holds: proved by tests/sdd_russh_advisory_records.rs::cargo_manifest_pins_russh_0_65_and_russh_sftp_4

  Scenario: FR-002 The resolved lock carries no advisory on the SSH transport
    Given the feature specification mandates "the resolved lock carries no advisory on the SSH transport"
    When  the implementation satisfies: cargo audit reads Cargo.lock
    Then  the observable contract holds: proved by tests/sdd_russh_advisory_records.rs::lock_carries_no_advisory_version_on_the_ssh_transport

  Scenario: FR-003 The crate compiles with the handler on the new trait signature
    Given the feature specification mandates "the crate compiles with the handler on the new trait signature"
    When  the implementation satisfies: cargo check --all-features --all-targets runs
    Then  the observable contract holds: proved by tests/sdd_russh_advisory_records.rs::check_server_key_takes_the_certificate_variant_and_rejects_it

  @security
  Scenario: FR-004 The client offers no host-certificate algorithm
    Given the feature specification mandates "the client offers no host-certificate algorithm"
    When  the implementation satisfies: the built client configuration sets the offered host-certificate list empty
    Then  the observable contract holds: proved by crate::adapters::ssh::internal::client::tests::client_config::test_no_host_certificate_algorithm_is_offered

  @security
  Scenario: FR-004 A presented certificate is rejected and not recorded
    Given the feature specification mandates "a presented certificate is rejected and not recorded"
    When  the implementation satisfies: the handler refuses the certificate variant, logs the host and the port, and writes no known_hosts record
    Then  the observable contract holds: proved by crate::adapters::ssh::internal::session::tests::certificate_is_rejected_and_not_recorded_sync

  @security
  Scenario: FR-005 The plain host-key decision is unchanged
    Given the feature specification mandates "the plain host-key decision is unchanged"
    When  the implementation satisfies: the handler passes a plain host key to verify_host_key with no new branch
    Then  the observable contract holds: proved by crate::adapters::ssh::internal::session::tests::skip_flag_accepts_any_host_key_sync
    And   the observable contract holds: proved by crate::adapters::ssh::internal::session::tests::recorded_key_mismatch_is_rejected_sync
    And   the observable contract holds: proved by crate::adapters::ssh::internal::session::tests::unknown_host_is_learned_via_tofu_sync

  Scenario: FR-006 The channel-open retry classification reads the typed error, and a resource shortage is transient
    Given the feature specification mandates "the retry classification reads the typed error and a resource shortage is transient"
    When  the implementation satisfies: the classifier matches the three exhaustion reasons on russh::Error and every other value fails through
    Then  the observable contract holds: proved by crate::adapters::ssh::internal::command::tests::transient_open_errors::exhaustion_reasons_are_transient
    And   the observable contract holds: proved by crate::adapters::ssh::internal::command::tests::transient_open_errors::other_reasons_and_errors_are_not_transient

  Scenario: FR-007 The project gate is green on the new library
    Given the feature specification mandates "the project gate is green on the new library"
    When  the implementation satisfies: the four gate commands run
    Then  the observable contract holds: proved by tests/sdd_russh_advisory_records.rs::gate_target_runs_the_four_verified_change_commands

  Scenario: FR-008 The wire behaviour of the new library passes the Python integration suites
    Given the feature specification mandates "the wire behaviour of the new library passes the Python integration suites"
    When  the implementation satisfies: the HTTP, transfer-progress and rsync HTTP suites run under pytest
    Then  the observable contract holds: proved by tests/sdd_russh_advisory_records.rs::the_three_python_suites_exist_and_are_requires_sshd_gated

  Scenario: FR-009 The published MCP surface does not change
    Given the feature specification mandates "the published MCP surface does not change"
    When  the implementation satisfies: it completes initialize and calls the tools
    Then  the observable contract holds: proved by tests/v4_smoke.rs::tests::prod_server_exposes_full_tool_surface

  Scenario: FR-010 The change is recorded
    Given the feature specification mandates "the change is recorded"
    When  the implementation satisfies: a reader opens CHANGELOG.md, docs/MIGRATION.md and entry TM-021
    Then  the observable contract holds: proved by tests/sdd_russh_advisory_records.rs::changelog_migration_and_tm021_record_the_move

  Scenario: FR-011 The adapter calls no session-level write, the one SFTP contract that changed
    Given the feature specification mandates "the adapter calls no session-level write, the one SFTP contract that changed"
    When  the implementation satisfies: every call it makes into the SFTP client is read
    Then  the observable contract holds: proved by tests/sdd_russh_advisory_records.rs::sftp_adapter_uses_file_level_writes_only
