Feature: Direct Dependency Refresh
  As the maintainer of the dependency surface
  I want the four direct requirements on their current release line
  So that the graph carries one copy of each and stays on a maintained line

  # One scenario per FR of spec.md, named with the FR id so the link is
  # machine-checkable. Tags are optional and closed: `@serial` runs the
  # scenario alone, `@security` counts it into the advisory security tally,
  # and `@planned` marks a scenario whose proof does not exist yet, because the
  # test that proves it belongs to the implement phase. A step outside the
  # published vocabulary (`speckit manual --topic verify-steps`) is reported
  # unbound. A scenario cites a test only when the test proves its Then.

  Scenario: FR-001 tower-http moves to the 0.7 line
    Given the feature specification mandates "tower-http moves to the 0.7 line"
    When  the implementation satisfies: the requirement moves to the 0.7 line
    Then  the observable contract holds: proved by tests/sdd_direct_dependency_records.rs::tower_http_moves_to_the_0_7_line

  Scenario: FR-002 base64 moves to the 0.23 line
    Given the feature specification mandates "base64 moves to the 0.23 line"
    When  the implementation satisfies: the requirement moves to the 0.23 line
    Then  the observable contract holds: proved by tests/sdd_direct_dependency_records.rs::base64_moves_to_the_0_23_line_with_one_copy

  Scenario: FR-003 sha2 and md-5 move together to their 0.11 lines
    Given the feature specification mandates "sha2 and md-5 move together to their 0.11 lines"
    When  the implementation satisfies: both requirements move to the 0.11 line
    Then  the observable contract holds: proved by tests/sdd_direct_dependency_records.rs::sha2_and_md5_move_together_and_the_digest_0_10_chain_is_gone

  Scenario: FR-004 the lock diff is confined
    Given the feature specification mandates "the lock diff is confined"
    When  the implementation satisfies: their package lists are diffed
    Then  the observable contract holds: proved by tests/sdd_direct_dependency_records.rs::lock_diff_is_confined_to_the_four_crates

  Scenario: FR-005 the bytes_b64 text is standard base64 and the hello vector stays
    Given the feature specification mandates "the bytes_b64 text is standard base64"
    When  the implementation satisfies: inline_payload_params encodes hello as aGVsbG8=
    Then  the observable contract holds: proved by crate::adapters::notifier::rmcp_notifier::tests::inline_payload_params_shape_matches_adr0012

  Scenario: FR-005 the bytes_b64 known-answer set covers empty and all byte values
    Given the feature specification mandates "the bytes_b64 known-answer set covers empty and all byte values"
    When  the implementation satisfies: inline_payload_params encodes the empty input and every byte value
    Then  the observable contract holds: proved by crate::adapters::notifier::rmcp_notifier::tests::inline_payload_params_known_answers

  Scenario: FR-005 the resume-prefix sha256 has a known-answer test
    Given the feature specification mandates "the resume-prefix sha256 has a known-answer test"
    When  the implementation satisfies: it hashes a six-byte file at offset 3 and at offset 0
    Then  the observable contract holds: proved by crate::adapters::sftp::internal::sftp::tests::verify_helpers::sha256_local_prefix_hashes_only_the_prefix_sync

  Scenario: FR-005 the rsync MD5 trailer has a known-answer test
    Given the feature specification mandates "the rsync MD5 trailer has a known-answer test"
    When  the implementation satisfies: FileHasher hashes the empty input and abc at protocol 31
    Then  the observable contract holds: proved by crate::adapters::rsync::wire::hash::tests::file_hasher_known_answers

  Scenario: FR-006 the trace layer keeps the streamed lines and gains one fixed-length line
    Given the feature specification mandates "the trace layer keeps the streamed lines and gains one fixed-length line"
    When  the implementation satisfies: the binary answers GET / and an initialize POST under RUST_LOG=debug
    Then  the observable contract holds: proved by tests/v7_protocol_http.rs::trace_layer_emits_six_debug_lines_for_two_responses_and_none_under_info

  @security
  Scenario: FR-007 no advisory is open and cargo audit stays clean
    Given the feature specification mandates "no advisory is open and cargo audit stays clean"
    When  the implementation satisfies: cargo audit reads Cargo.lock
    Then  the observable contract holds: proved by tests/sdd_direct_dependency_records.rs::no_advisory_is_open_and_only_chrono_warns

  Scenario: FR-008 the gate is green on the moved set
    Given the feature specification mandates "the gate is green on the moved set"
    When  the implementation satisfies: the gate commands run
    Then  the observable contract holds: proved by tests/sdd_direct_dependency_records.rs::gate_target_runs_the_four_commands

  Scenario: FR-009 the change is recorded and historical records stay as written
    Given the feature specification mandates "the change is recorded and historical records stay as written"
    When  the implementation satisfies: a reader opens CHANGELOG.md, docs/MIGRATION.md or session.md
    Then  the observable contract holds: proved by tests/sdd_direct_dependency_records.rs::changelog_migration_and_session_record_the_move

  Scenario: FR-010 speckit validate adds no finding to the baseline
    Given the feature specification mandates "speckit validate adds no finding to the baseline"
    When  the implementation satisfies: speckit validate runs over the corpus
    Then  the observable contract holds: proved by tests/sdd_direct_dependency_records.rs::the_validate_baseline_is_recorded

  Scenario: FR-011 no other dependency and no new surface
    Given the feature specification mandates "no other dependency and no new surface"
    When  the implementation satisfies: make tools-export-check runs and the initialize result is read
    Then  the observable contract holds: proved by tests/sdd_direct_dependency_records.rs::no_other_dependency_and_no_new_surface
