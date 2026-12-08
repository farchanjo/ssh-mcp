Feature: Deepen The Nine Remaining Non Fake Module Pass Through
  As a maintainer of the terminal, registry, flush and lane paths
  I want the measured non-fake forwards retired or recorded as residuals
  So that the code keeps its design and the fake slice follows

  # One scenario per FR of spec.md, named with the FR id so the link is
  # machine-checkable. Program context:
  # doc/arch/quality/code-quality-roadmap.md (F-03b, slice 014). ADR 0015
  # forbids a new suppression; ADR 0019 records the census and residuals.

  Scenario: FR-001 census the nine sites before editing
    Given the feature specification mandates "census the nine sites before editing"
    When  the implementation satisfies: five sites are retired and four are recorded as residuals
    Then  the observable contract holds: proved by crate::adapters::capability::registry::tests::forget_peer_removes_state

  Scenario: FR-002 one RsyncSession terminate
    Given the feature specification mandates "one RsyncSession terminate"
    When  the implementation satisfies: one terminate takes a TerminalStatus
    Then  the observable contract holds: proved by crate::domain::rsync::tests::complete_lands_terminal_state_idempotently
    And   the observable contract holds: proved by crate::domain::rsync::tests::fail_lands_terminal_state_idempotently
    And   the observable contract holds: proved by crate::domain::rsync::tests::cancel_lands_terminal_state_idempotently

  Scenario: FR-003 forget_peer returns a result and drop_session is inlined
    Given the feature specification mandates "forget_peer returns a result and drop_session is inlined"
    When  the implementation satisfies: the removal result is returned and the test helper is inlined
    Then  the observable contract holds: proved by crate::adapters::capability::registry::tests::forget_peer_removes_state
    And   the observable contract holds: proved by crate::adapters::lifecycle::cascade::tests::drop_session_removes_entry

  @security
  Scenario: FR-004 record the four residuals
    Given the feature specification mandates "record the four residuals"
    When  the implementation satisfies: each residual keeps its reason in the record
    Then  the observable contract holds: proved by crate::adapters::clock::fake::tests::set_resets_now_ms
    And   the observable contract holds: proved by crate::adapters::subscription::flush_state::tests::mark_dirty_alone_is_pending_work

  Scenario: FR-005 no behavior or wire change and no new suppression
    Given the feature specification mandates "no behavior or wire change and no new suppression"
    When  the implementation satisfies: the render test is green and tools-export-check has no diff
    Then  the observable contract holds: proved by crate::infra::mcp::render::connection::tests::disconnect_render_emits_block

  Scenario: FR-006 the non-fake slice is measured, not forced to zero
    Given the feature specification mandates "the non-fake slice is measured, not forced to zero"
    When  the implementation satisfies: the repo has five fewer findings and the fakes remain
    Then  the observable contract holds: proved by crate::adapters::subscription::subscriber_lane::tests::inline_lane_counter_tracks_opt_in_and_close_sync
