Feature: Sub Open Resource Check
  As the maintainer of the subscription surface
  I want sub_open to refuse a missing repository-backed resource
  So that a typo opens no lane and both subscribe surfaces answer alike

  # One scenario per FR of spec.md, named with the FR id so the link is
  # machine-checkable. Tags are optional and closed: `@serial` runs the
  # scenario alone, `@security` counts it into the advisory security tally,
  # and `@planned` marks a scenario whose proof does not exist yet. A step
  # outside the published vocabulary (`speckit manual --topic verify-steps`)
  # is reported unbound. A scenario cites a test only when the test proves its
  # Then; every proving test here is a `#[tokio::test]` with a sync `#[test]`
  # wrapper or a `#[test]`.
  #
  # Decision provenance: the per-kind answer code was chosen by the
  # orchestrator under the owner's instruction to proceed and is recorded in
  # ADR 0007 for the owner's review.

  Scenario: FR-001 a missing repository-backed resource is refused
    Given the feature specification mandates "a missing repository-backed resource is refused"
    When  the implementation satisfies: sub_open runs for each kind
    Then  the observable contract holds: proved by crate::application::subscription_admin::subscribe::tests::subscribe_unknown_shell_is_refused_sync
    And   the observable contract holds: proved by crate::application::subscription_admin::subscribe::tests::subscribe_unknown_command_is_refused_sync
    And   the observable contract holds: proved by crate::application::subscription_admin::subscribe::tests::subscribe_unknown_transfer_is_refused_sync
    And   the observable contract holds: proved by crate::application::subscription_admin::subscribe::tests::subscribe_unknown_session_is_refused_sync

  Scenario: FR-002 a refusal costs nothing
    Given the feature specification mandates "a refusal costs nothing"
    When  the implementation satisfies: sub_open runs
    Then  the observable contract holds: proved by crate::application::subscription_admin::subscribe::tests::refused_sub_open_leaves_no_lane_and_no_debouncer_sync

  Scenario: FR-003 forward, serial and rsync stay permissive
    Given the feature specification mandates "forward, serial and rsync stay permissive"
    When  the implementation satisfies: sub_open runs for each
    Then  the observable contract holds: proved by crate::application::subscription_admin::subscribe::tests::forward_serial_and_rsync_stay_permissive_sync

  Scenario: FR-004 the kind policy exists once
    Given the feature specification mandates "the kind policy exists once"
    When  the implementation satisfies: the shared policy is searched
    Then  the observable contract holds: proved by tests/sdd_sub_open_resource_check_records.rs::the_kind_policy_exists_once_and_both_use_cases_call_it

  Scenario: FR-005 the tool answer carries the per-kind code
    Given the feature specification mandates "the tool answer carries the per-kind code"
    When  the implementation satisfies: the sub_open helper runs the guarded use case and renders the refusal
    Then  the observable contract holds: proved by crate::infra::mcp::tool_router::tests::sub_open_refusal_answers_per_kind_code_sync

  Scenario: FR-006 the false documents state the truth
    Given the feature specification mandates "the false documents state the truth"
    When  the implementation satisfies: a reader opens them
    Then  the observable contract holds: proved by tests/sdd_sub_open_resource_check_records.rs::api_documents_the_per_kind_code
    And   the observable contract holds: proved by tests/sdd_sub_open_resource_check_records.rs::operations_separates_sub_open_from_resources_subscribe
    And   the observable contract holds: proved by tests/sdd_sub_open_resource_check_records.rs::the_agent_guides_state_the_per_kind_code

  Scenario: FR-007 session.md records the out-of-scope defects
    Given the feature specification mandates "session.md records the out-of-scope defects"
    When  the implementation satisfies: a reader opens session.md
    Then  the observable contract holds: proved by tests/sdd_sub_open_resource_check_records.rs::session_records_the_out_of_scope_defects

  @security
  Scenario: FR-008 no other wire change
    Given the feature specification mandates "no other wire change"
    When  the implementation satisfies: make tools-export-check runs
    Then  the observable contract holds: proved by tests/sdd_sub_open_resource_check_records.rs::the_catalogue_keeps_the_frozen_description

  Scenario: FR-009 the gate is green on the repaired tree
    Given the feature specification mandates "the gate is green on the repaired tree"
    When  the implementation satisfies: the gate commands run
    Then  the observable contract holds: proved by tests/sdd_sub_open_resource_check_records.rs::gate_runs_four_commands

  Scenario: FR-010 speckit validate adds no finding to the baseline
    Given the feature specification mandates "speckit validate adds no finding to the baseline"
    When  the implementation satisfies: speckit validate runs over the corpus
    Then  the observable contract holds: proved by tests/sdd_sub_open_resource_check_records.rs::the_validate_baseline_is_recorded

  Scenario: FR-012 a terminal repository row is accepted
    Given the feature specification mandates "a terminal repository row is accepted"
    When  the implementation satisfies: sub_open runs for each
    Then  the observable contract holds: proved by crate::application::subscription_admin::subscribe::tests::completed_command_row_is_accepted_sync
    And   the observable contract holds: proved by crate::application::subscription_admin::subscribe::tests::completed_transfer_row_is_accepted_sync

  Scenario: FR-013 a refusal is not cached under its idempotency key
    Given the feature specification mandates "a refusal is not cached under its idempotency key"
    When  the implementation satisfies: the same key is retried after the resource exists
    Then  the observable contract holds: proved by crate::infra::mcp::tool_router::tests::refused_sub_open_is_not_cached_under_its_idempotency_key_sync

  Scenario: FR-011 the production composition installs the guard
    Given the feature specification mandates "the production composition installs the guard"
    When  the implementation satisfies: UseCases::sub_subscribe runs for a missing shell, command, transfer and session and for a forward URI
    Then  the observable contract holds: proved by tests/sub_open_resource_check.rs::production_sub_subscribe_refuses_missing_resources_and_opens_forward_sync
