Feature: Subscription Stability and Producer Buffers
  As the maintainer of the subscription and producer surfaces
  I want idle subscriptions to be silent, terminal resources to release their
  state, reads to be bounded and producer buffers to copy only new bytes
  So that a host can keep a subscription open without a core at 100% and
  without unbounded memory

  # One scenario per FR of spec.md, named with the FR id so the link is
  # machine-checkable. Tags are closed: `@serial` runs the scenario alone,
  # `@security` counts it into the advisory security tally, and `@planned`
  # marks a scenario whose proof does not exist yet. Every proving test is a
  # `#[tokio::test]` or a `#[test]`, so every scenario stays `@planned`.
  #
  # Decision provenance: the five-area split and the boundary were decided by
  # the orchestrator under the owner's instruction and are registered for the
  # owner's review; the mechanisms are plan decisions (research.md §10,
  # ADR 0009).

  @planned
  Scenario: FR-001 the waker arm broadcasts only when the resource is dirty
    Given a subscribed resource with no pending bytes
    When  a poke stores a waker permit and another arm broadcasts first
    Then  the later waker wakeup sees a clean flag and stays silent
    And   a genuine zero-byte poke still delivers exactly once
    And   a zero threshold still delivers the recorded window

  @planned
  Scenario: FR-002 the force-flush tick is dirty-gated
    Given a resource with no new bytes
    When  the force-flush interval elapses
    Then  no notification is delivered
    And   pending bytes are delivered at the next force flush
    And   a zero-threshold write is still delivered

  @planned
  Scenario: FR-003 the keepalive is the only idle broadcast
    Given an idle subscribed resource
    When  the keepalive interval elapses
    Then  one notification is delivered per interval
    And   the keepalive clears the pending flag
    And   the force-flush counter does not move

  @planned
  Scenario: FR-004 a threshold crossing is rate-limited
    Given a 10 ms cooldown
    When  100 threshold windows are recorded in a tight loop
    Then  at most 25 notifications are delivered
    And   bytes recorded during the cooldown are included in the next window
    And   a stale flush permit is silent

  @planned
  Scenario: FR-005 every terminal path flushes, closes, drops and stops
    Given a resource with pending bytes and one lane
    When  the resource reaches a terminal state
    Then  one final notification is delivered before the close
    And   the lane, the peer subscription, the task and the maps are gone

  @planned
  Scenario: FR-006 session and agent disconnect close the health lane
    Given a session with a shell, a command, a transfer and a health lane
    When  the session or its agent disconnects
    Then  every lane closes, including session://<id>/health
    And   no debouncer or per-resource entry survives

  @planned
  Scenario: FR-007 a remote shell EOF marks the shell closed
    Given a reader that observes Eof
    When  the reader loop ends
    Then  the local tail is flushed
    And   the shell is marked closed and its lane is gone

  @planned
  Scenario: FR-008 serial close and reader EOF publish a final event then close
    Given an open serial port with a lane
    When  the port closes or the reader exits
    Then  one final sequence and poke are published
    And   the resource-end operation runs and the cursors clear

  @planned
  Scenario: FR-009 rsync terminal states publish and close
    Given an rsync session with a lane
    When  SyncCompleted or SessionFailed arrives
    Then  one terminal event is published
    And   the resource-end operation runs

  @planned
  Scenario: FR-010 auto_close and lease are enforced
    Given a lane opened with auto_close or lease
    When  its grace or TTL elapses
    Then  the lane closes through the normal close path
    And   a later sub_close answers SUB_NOT_FOUND

  @planned
  Scenario: FR-011 peer GC closes closed-peer lanes
    Given one closed peer lane and one live peer lane
    When  the peer GC ticks
    Then  only the closed lane closes and its state is removed
    And   the hexagonal registry is pruned

  @planned
  Scenario: FR-012 terminal cleanup is idempotent and race-safe
    Given a double terminal and a terminal racing an open or a close
    When  the race resolves
    Then  at most one final notification is delivered
    And   no orphaned task or recreated entry remains

  @planned
  Scenario: FR-013 the end link respects P-01 and forms no cycle
    Given the resource-end link installed by composition
    When  the last consumer leaves and every external handle drops
    Then  the registry and the adapter are released
    And   no adapter imports crate::application

  @planned
  Scenario: FR-014 resources/read is bounded per call
    Given more than the configured cap buffered
    When  resources/read runs
    Then  the payload is at most the cap
    And   buffer_size, last_seq, status, kind and mime are unchanged
    And   a command render never drops a byte counted into the cursor at any cap value, including above 64 KiB and 0

  @planned
  Scenario: FR-015 cursor=auto paginates without skipping or freezing
    Given three times the cap buffered
    When  cursor=auto repeats until empty
    Then  the concatenated stream equals the produced bytes
    And   the cursor is non-decreasing and a UTF-8 boundary is respected
    And   the next read starts exactly after the delivered window

  @planned
  Scenario: FR-016 truncation compensation reaches every cursor index
    Given a ring that wrapped under a slow reader
    When  the reader polls with cursor=auto
    Then  the legacy and hexagonal cursors are decremented
    And   the serial cursor saturates at zero

  @planned
  Scenario: FR-017 the no-inline fast path allocates nothing
    Given a warm resource with no inline lane
    When  the producer records bytes, allocates a sequence and pokes
    Then  the subscription hot path allocates zero bytes
    And   the inline lane counter tracks opt-in and close

  @planned
  Scenario: FR-018 inline bursts are coalesced
    Given a 10 ms coalescing window
    When  1,000 windows arrive inside the window
    Then  fewer than 1,000 notifications are delivered
    And   seq and cursor_after stay strictly monotonic and gap-free

  @planned
  Scenario: FR-019 resource end removes every per-resource entry
    Given eight open and end cycles
    When  the last terminal returns
    Then  every per-resource map is empty
    And   a post-terminal read restarts at cursor zero

  @planned
  Scenario: FR-020 sub_replay reaches a consumer
    Given a lane and a replay
    When  the replay runs
    Then  the receiver drains the marker
    And   no task outlives the composition

  @planned
  Scenario: FR-021 producer buffers append and evict without full copies
    Given a 10 MiB buffer
    When  8 KiB chunks are published
    Then  only the new chunk is copied
    And   the snapshot shares the existing chunks

  @planned
  Scenario: FR-022 buffer semantics and loom invariants are preserved
    Given a writer that appends and evicts and a reader that snapshots
    When  the loom model explores the interleavings
    Then  the snapshot is a complete prefix
    And   its length never exceeds the cap

  @security
  @planned
  Scenario: FR-023 no wire change and the code rules hold
    Given the repaired tree
    When  make tools-export-check runs
    Then  both catalogue files are unchanged
    And   no new unwrap, allow, super import or feature comment is added

  @security
  @planned
  Scenario: FR-024 the gate is green and the corpus is current
    Given the repaired tree
    When  the gate commands and speckit validate run
    Then  every command exits zero
    And   validate reports zero errors and zero warnings
    And   session.md and the observability document record the repairs
