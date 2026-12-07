Feature: Session Reuse Safety
  As an orchestrator that fans out connects
  I want concurrent auto connects to share one connection
  So that one-shot runs and health probes do not multiply or destroy sessions

  # One scenario per FR of spec.md, named with the FR id so the link is
  # machine-checkable. Tags are closed: `@serial` runs the scenario alone,
  # `@security` counts it into the advisory security tally, and `@planned`
  # marks a scenario whose proof does not bind yet. `speckit verify` binds a
  # `proved by` citation only to a sync `#[test]` function, so the async
  # proofs stay `@planned` and are named in `spec.md` instead.
  #
  # Decision provenance: the orchestrator split the measured problem into the
  # three defects under the owner's instruction; the single-flight mechanism
  # is the plan's decision (ADR 0010).

  @planned
  Scenario: FR-001 concurrent auto connects for one identity share one handshake
    Given the feature specification mandates "two concurrent auto connects for one identity share one handshake"
    When  the implementation satisfies: both callers converge on one connection and the follower performs no health probe
    Then  one handshake runs and both outcomes name one session

  @planned
  Scenario: FR-002 a follower returns the leader session as Reused
    Given the feature specification mandates "a follower returns the leader session as Reused"
    When  the implementation satisfies: the follower renders Reused with the leader entity and its own persistent flag
    Then  no row is inserted and the follower never probes

  @planned
  Scenario: FR-003 a leader failure reaches every follower and releases the slot
    Given the feature specification mandates "a leader failure reaches every follower and releases the slot"
    When  the implementation satisfies: every follower wakes with the leader error and a later connect runs a fresh handshake
    Then  no follower hangs and the slot is free

  @planned
  Scenario: FR-004 force_new and suggest keep their semantics
    Given the feature specification mandates "force_new and suggest keep their semantics"
    When  the implementation satisfies: force_new creates two sessions and suggest never waits on a flight
    Then  both keep their pre-feature behavior

  Scenario: FR-005 the in-flight state is a lock-free port with an adapter
    Given the feature specification mandates "the in-flight state is a lock-free port with an adapter"
    When  the implementation satisfies: the loom model explores the interleavings with exactly one leader and no lost wakeup
    Then  the observable contract holds: proved by tests/lockfree_invariants.rs::loom_connect_flight_single_leader

  @planned
  Scenario: FR-006 ssh_run disconnects only a session it created
    Given the feature specification mandates "ssh_run disconnects only a session it created"
    When  the implementation satisfies: a reused session stays open and a created one is disconnected
    Then  the reused session keeps its shells, commands, transfers and forwards

  Scenario: FR-007 DISCONNECTED reflects the real outcome and the shape is fixed
    Given the feature specification mandates "DISCONNECTED reflects the real outcome and the shape is fixed"
    When  the implementation satisfies: both channels render false on reuse and keep their names and types
    Then  the observable contract holds: proved by crate::infra::mcp::render::execute::tests::run_render_emits_disconnected_false_when_session_kept

  Scenario: FR-008 the health probe is bounded end to end
    Given the feature specification mandates "the health probe is bounded end to end"
    When  the implementation satisfies: a timed-out probe maps to Timeout and the pending open returns at the deadline
    Then  the observable contract holds: proved by crate::adapters::ssh::russh_adapter::tests::health_check_timeout_maps_to_timeout

  @planned
  Scenario: FR-009 a timed-out probe marks the session unhealthy and purges it
    Given the feature specification mandates "a timed-out probe marks the session unhealthy and purges it"
    When  the implementation satisfies: the session is removed and counted as replaced
    Then  both probe loops treat the timeout like any probe error

  @planned
  Scenario: FR-010 health probes stay serial
    Given the feature specification mandates "health probes stay serial"
    When  the implementation satisfies: the probes run in order and the newest-first result is preserved
    Then  no task is spawned per probe

  Scenario: FR-011 ADR 0010 records the decision before code
    Given the feature specification mandates "ADR 0010 records the decision before code"
    When  the implementation satisfies: the ADR carries the accepted decision, the alternatives and both consequence directions
    Then  the observable contract holds: proved by tests/session_reuse_safety.rs::tests::adr_0010_records_the_single_flight_decision

  @security
  Scenario: FR-012 the gate is green and no wire artifact moves
    Given the feature specification mandates "the gate is green and no wire artifact moves"
    When  the implementation satisfies: the gate exits zero and the ssh_run shape keeps its lines and keys
    Then  the observable contract holds: proved by tests/session_reuse_safety.rs::tests::wire_shape_is_unchanged
