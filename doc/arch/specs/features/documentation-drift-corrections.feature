Feature: Documentation Drift Corrections
  As the maintainer of the published documentation
  I want the six drifted statements corrected to the code they describe
  So that an operator or a host neither runs a needless step nor branches on a code that never arrives

  # One scenario per FR of spec.md, named with the FR id so the link is
  # machine-checkable. Tags are optional and closed: `@serial` runs the
  # scenario alone, `@security` counts it into the advisory security tally,
  # and `@planned` marks a scenario whose proof does not exist yet. This
  # feature edits prose; each scenario cites the record test that reads the
  # corrected text. A step outside the published vocabulary (`speckit manual
  # --topic verify-steps`) is reported unbound.
  #
  # Decision provenance: every decision here was taken in this session on the
  # owner's instruction to carry the whole update plan forward, and it is
  # recorded for the owner's review.

  Scenario: FR-001 the upgrade guide says a stale lock re-resolves by itself
    Given the feature specification mandates "the upgrade guide says a stale lock re-resolves by itself"
    When  the implementation satisfies: the stale-lock sentence is read
    Then  the observable contract holds: proved by tests/sdd_documentation_drift_records.rs::the_upgrade_guide_says_a_stale_lock_resolves_by_itself

  Scenario: FR-002 INTERNAL_ERROR is reachable on resources/*
    Given the feature specification mandates "iNTERNAL_ERROR is reachable on resources/*"
    When  the implementation satisfies: the INTERNAL_ERROR bullet is read
    Then  the observable contract holds: proved by tests/sdd_documentation_drift_records.rs::internal_error_documents_the_lane_caps

  Scenario: FR-003 the cap codes are the ones the code emits
    Given the feature specification mandates "the cap codes are the ones the code emits"
    When  the implementation satisfies: the two cap rows are read
    Then  the observable contract holds: proved by tests/sdd_documentation_drift_records.rs::the_cap_codes_are_the_emitted_ones

  Scenario: FR-004 the filter compile failure is INVALID_ARGUMENT
    Given the feature specification mandates "the filter compile failure is INVALID_ARGUMENT"
    When  the implementation satisfies: they are read after the change
    Then  the observable contract holds: proved by tests/sdd_documentation_drift_records.rs::the_filter_compile_failure_is_invalid_argument_everywhere_but_the_configuration_promise

  Scenario: FR-005 the sub_open error list names only emitted codes
    Given the feature specification mandates "the sub_open error list names only emitted codes"
    When  the implementation satisfies: the sub_open error list is read
    Then  the observable contract holds: proved by tests/sdd_documentation_drift_records.rs::the_sub_open_error_list_names_only_emitted_codes

  Scenario: FR-006 the daemon subscribe op reports SUBSCRIBE_FAILED
    Given the feature specification mandates "the daemon subscribe op reports SUBSCRIBE_FAILED"
    When  the implementation satisfies: the subscribe error list is read
    Then  the observable contract holds: proved by tests/sdd_documentation_drift_records.rs::the_daemon_subscribe_op_reports_subscribe_failed

  Scenario: FR-007 nothing else changes
    Given the feature specification mandates "nothing else changes"
    When  the implementation satisfies: git diff --name-only and make tools-export-check run
    Then  the observable contract holds: proved by tests/sdd_documentation_drift_records.rs::the_seven_named_documents_and_session_carry_the_corrections

  Scenario: FR-008 speckit validate adds no finding to the baseline
    Given the feature specification mandates "speckit validate adds no finding to the baseline"
    When  the implementation satisfies: speckit validate runs over the corpus
    Then  the observable contract holds: proved by tests/sdd_documentation_drift_records.rs::the_validate_baseline_is_recorded

  Scenario: FR-009 the defects and the open item are recorded in session.md
    Given the feature specification mandates "the defects and the open item are recorded in session.md"
    When  the implementation satisfies: the two sections are read
    Then  the observable contract holds: proved by tests/sdd_documentation_drift_records.rs::session_records_the_three_defects_and_the_open_item

  Scenario: FR-010 the decision is recorded with its provenance
    Given the feature specification mandates "the decision is recorded with its provenance"
    When  the implementation satisfies: the provenance sentence is searched
    Then  the observable contract holds: proved by tests/sdd_documentation_drift_records.rs::the_provenance_sentence_appears_in_each_artifact
