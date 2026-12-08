Feature: Replace The Three Bare Numeric Type Code Switches With Typed
  As a maintainer of the lifecycle, rsync wire and serial paths
  I want each numeric type code to be an enum discriminant
  So that a new variant is compiler-checked and the switch.type-code item retires

  # One scenario per FR of spec.md, named with the FR id so the link is
  # machine-checkable. Tags are closed: `@security` counts the scenario into
  # the advisory security tally, `@planned` marks a proof that does not bind
  # yet. The program context is doc/arch/quality/code-quality-roadmap.md (F-01)
  # and ADR 0015.

  Scenario: FR-001 the lifecycle state tag is an enum discriminant
    Given the feature specification mandates "the lifecycle state tag is an enum discriminant"
    When  the implementation satisfies: the tags are 0 to 3 and every tag round-trips
    Then  the observable contract holds: proved by crate::domain::lifecycle::tests::discriminants_match_as_u8
    And   the observable contract holds: proved by crate::domain::lifecycle::tests::state_from_u8_round_trips

  Scenario: FR-002 the mplex wire tag is an enum discriminant
    Given the feature specification mandates "the mplex wire tag is an enum discriminant"
    When  the implementation satisfies: the known bytes are the rsync.h values and an unknown byte is preserved
    Then  the observable contract holds: proved by crate::adapters::rsync::wire::io::tests::wire_table_round_trips_every_known_tag
    And   the observable contract holds: proved by crate::adapters::rsync::wire::io::tests::tag_wire_bytes_match_rsync_h

  @security
  Scenario: FR-003 serial data bits are a typed decoder
    Given the feature specification mandates "serial data bits are a typed decoder"
    When  the implementation satisfies: the four widths map to tokio_serial and any other byte is Err
    Then  the observable contract holds: proved by crate::adapters::serial::state::tests::data_bits_try_from_maps_every_accepted_width
    And   the observable contract holds: proved by crate::adapters::serial::state::tests::config_new_sets_8n1_defaults

  Scenario: FR-004 no behavior or wire change
    Given the feature specification mandates "no behavior or wire change"
    When  the implementation satisfies: the rsync smoke suite is green and the tool catalogue is unchanged
    Then  the observable contract holds: proved by crate::adapters::rsync::wire::io::tests::tag_wire_bytes_match_rsync_h

  Scenario: FR-005 the recurrence item retires
    Given the feature specification mandates "the recurrence item retires"
    When  the implementation satisfies: the gate is green and switch.type-code is zero on two validate runs
    Then  the observable contract holds: proved by crate::adapters::rsync::wire::io::tests::tag_unknown_preserves_byte
