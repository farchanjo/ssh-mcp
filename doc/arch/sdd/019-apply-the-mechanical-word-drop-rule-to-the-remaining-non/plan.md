# Implementation Plan: Apply The Mechanical Word Drop Rule To The Remaining Non-Adapter Tests

## Overview

284 non-adapter test names. The rule is in `spec.md`; cited tests keep their
names. No ADR; bodies, attributes and runtimes are untouched.

## Census

Run `speckit validate --offline --full` and the 018 checker
(`target/census/check_rule.py` pattern) over the non-adapter findings. Record
each name, citation status and decision in `plan.md`. Groups: `application`
118, `embed` 85, `infra` 75, `composition` 6.

## Gate

The gate is the 016 plan's
(`doc/arch/sdd/016-census-and-resolve-the-sixty-module-shallow-findings-fold-a/plan.md`);
the checker is the only extra. `speckit missing --offline --limit 500` shows no
new item.

## File Map

| File | Requirement |
| --- | --- |
| the non-adapter test modules the census names | FR-001 to FR-003 |
| `doc/arch/sdd/019-.../`, the feature file | FR-003 |

## Constitution

P-06 (gate), P-09 (en-US), D-05 (names), D-12 (one slice), ADR 0015
(program).

## Rollback

Revert a rename; the body is identical.

## Open Decisions

None; the rule is fixed and the census only applies it.

Worked example: `doc/arch/sdd/018-rename-the-long-or-underscore-heavy-test-names-in-the/plan.md`; program context: `doc/arch/sdd/015-census-and-resolve-the-nine-fake-adapter-module-pass-through/plan.md`.

## Final Census

# Feature 019 non-adapter test-name census

Detector: `speckit validate --offline --full` `name.hard-to-describe` under `src/{application,embed,infra,composition}/` (tests/** was not flagged).
Rule: a kept new name is the old word list in the same order, minus only `test`, `the`, `a`, `an`, `is`, `are`, `does`, `when`, `with`, `for`, `of`, `to`, `returns` and the module-redundant subject prefix (file-stem tokens).
`residual` = still flagged or out of scope. Only flagged names are in scope. `cited` = the name appears in `doc/arch`.

rows=284 kept=9 residual=275

| file:line | old | new | decision | reason | cited |
|---|---|---|---|---|---|
| src/application/list_resources.rs:225 | `collect_transfer_resources` | - | residual | production name (017 scope) | yes |
| src/application/read_resource.rs:1192 | `parse_uri_supports_every_scheme` | `parse_uri_supports_every_scheme` | residual | no filler or module prefix to drop | no |
| src/application/read_resource.rs:1211 | `parse_uri_rejects_unsafe_id_charset` | `parse_uri_rejects_unsafe_id_charset` | residual | no filler or module prefix to drop | no |
| src/application/read_resource.rs:1229 | `parse_uri_accepts_uuidv7_and_legacy_id_charsets` | `parse_uri_accepts_uuidv7_and_legacy_id_charsets` | residual | no filler or module prefix to drop | no |
| src/application/read_resource.rs:1240 | `parse_uri_rejects_bad_scheme_with_diagnostic` | `parse_uri_rejects_bad_scheme_diagnostic` | residual | still above detector | no |
| src/application/read_resource.rs:1249 | `parse_uri_rejects_missing_id` | `parse_uri_rejects_missing_id` | residual | no filler or module prefix to drop | no |
| src/application/read_resource.rs:1257 | `parse_uri_rejects_bad_subpath` | `parse_uri_rejects_bad_subpath` | residual | no filler or module prefix to drop | no |
| src/application/read_resource.rs:1269 | `parse_uri_rejects_bad_cursor` | `parse_uri_rejects_bad_cursor` | residual | no filler or module prefix to drop | no |
| src/application/read_resource.rs:1280 | `read_shell_returns_buffer_slice_and_advances_cursor` | - | residual | cited in doc/arch | yes |
| src/application/read_resource.rs:1320 | `read_shell_with_auto_cursor_returns_only_fresh_bytes` | - | residual | cited in doc/arch | yes |
| src/application/read_resource.rs:1355 | `read_shell_with_explicit_cursor_overrides_registry_state` | - | residual | cited in doc/arch | yes |
| src/application/read_resource.rs:1378 | `read_shell_unknown_id_returns_shell_not_found` | `shell_unknown_id_shell_not_found` | residual | still above detector | no |
| src/application/read_resource.rs:1391 | `read_command_concatenates_stdout_and_stderr_lengths` | - | residual | cited in doc/arch | yes |
| src/application/read_resource.rs:1424 | `read_command_second_auto_poll_with_no_new_bytes_returns_empty` | - | residual | cited in doc/arch | yes |
| src/application/read_resource.rs:1459 | `read_command_cursor_landing_inside_stderr_slices_only_remaining_stderr` | - | residual | cited in doc/arch | yes |
| src/application/read_resource.rs:1491 | `read_command_unknown_id_returns_command_not_found` | `command_unknown_id_command_not_found` | residual | still above detector | no |
| src/application/read_resource.rs:1504 | `read_transfer_renders_json_payload` | `transfer_renders_json_payload` | residual | still above detector | no |
| src/application/read_resource.rs:1528 | `read_transfer_unknown_id_returns_transfer_not_found` | `transfer_unknown_id_transfer_not_found` | residual | still above detector | no |
| src/application/read_resource.rs:1541 | `read_session_renders_json_payload_with_health_status` | `session_renders_json_payload_health_status` | residual | still above detector | no |
| src/application/read_resource.rs:1563 | `read_session_never_probed_renders_unknown_status` | `session_never_probed_renders_unknown_status` | residual | still above detector | no |
| src/application/read_resource.rs:1577 | `read_session_unknown_id_returns_session_not_found` | `session_unknown_id_session_not_found` | residual | still above detector | no |
| src/application/read_resource.rs:1591 | `read_forward_renders_json_payload` | `forward_renders_json_payload` | residual | still above detector | no |
| src/application/read_resource.rs:1614 | `read_forward_unknown_id_returns_forward_not_found` | `forward_unknown_id_forward_not_found` | residual | still above detector | no |
| src/application/read_resource.rs:1627 | `malformed_uri_returns_invalid_argument` | - | residual | cited in doc/arch | yes |
| src/application/read_resource.rs:1640 | `shell_cursor_advance_persists_across_consecutive_reads` | `shell_cursor_advance_persists_across_consecutive_reads` | residual | no filler or module prefix to drop | no |
| src/application/read_resource.rs:1667 | `window_end_zero_max_returns_the_whole_tail` | `window_end_zero_max_whole_tail` | residual | still above detector | no |
| src/application/read_resource.rs:1673 | `window_end_past_the_tail_clamps_to_the_tail` | `window_end_past_tail_clamps_tail` | residual | still above detector | no |
| src/application/read_resource.rs:1680 | `window_end_exact_boundary_is_the_boundary` | `window_end_exact_boundary_boundary` | residual | still above detector | no |
| src/application/read_resource.rs:1686 | `utf8_safe_end_backs_off_a_split_code_point` | `utf8_safe_end_backs_off_split_code_point` | residual | still above detector | no |
| src/application/read_resource.rs:1696 | `utf8_safe_end_keeps_progress_on_a_tiny_window` | `utf8_safe_end_keeps_progress_on_tiny_window` | residual | still above detector | no |
| src/application/read_resource.rs:1703 | `split_combined_window_serves_stdout_first` | `split_combined_window_serves_stdout_first` | residual | no filler or module prefix to drop | no |
| src/application/read_resource.rs:1713 | `split_combined_window_zero_max_serves_everything` | `split_combined_window_zero_max_serves_everything` | residual | no filler or module prefix to drop | no |
| src/application/read_resource.rs:1723 | `command_cap_between_stdout_and_multibyte_stderr_does_not_split_utf8` | `command_cap_between_stdout_and_multibyte_stderr_not_split_utf8` | residual | still above detector | no |
| src/application/read_resource.rs:1746 | `read_shell_is_capped_per_call_sync` | - | residual | cited in doc/arch | yes |
| src/application/read_resource.rs:1751 | `read_shell_is_capped_per_call` | - | residual | cited in doc/arch | yes |
| src/application/read_resource.rs:1788 | `read_command_is_capped_per_call_sync` | - | residual | cited in doc/arch | yes |
| src/application/read_resource.rs:1793 | `read_command_is_capped_per_call` | - | residual | cited in doc/arch | yes |
| src/application/read_resource.rs:1825 | `read_forward_is_capped_per_call_sync` | - | residual | cited in doc/arch | yes |
| src/application/read_resource.rs:1831 | `read_forward_is_capped_per_call` | - | residual | cited in doc/arch | yes |
| src/application/read_resource.rs:1863 | `auto_cursor_paginates_without_skip_or_freeze_sync` | - | residual | cited in doc/arch | yes |
| src/application/read_resource.rs:1868 | `auto_cursor_paginates_without_skip_or_freeze` | - | residual | cited in doc/arch | yes |
| src/application/read_resource.rs:1909 | `cap_boundary_is_utf8_safe_sync` | - | residual | cited in doc/arch | yes |
| src/application/read_resource.rs:1914 | `cap_boundary_is_utf8_safe` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/filter.rs:73 | `set_filter_hot_reloads_regex` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/filter.rs:101 | `set_filter_invalid_regex_returns_invalid_argument` | `set_filter_invalid_regex_invalid_argument` | residual | still above detector | no |
| src/application/subscription_admin/filter.rs:125 | `set_filter_unknown_returns_sub_not_found` | `set_filter_unknown_sub_not_found` | residual | still above detector | no |
| src/application/subscription_admin/filter.rs:138 | `set_filter_clear_with_none_round_trips` | `set_filter_clear_none_round_trips` | residual | still above detector | no |
| src/application/subscription_admin/query.rs:238 | `list_subs_returns_all_when_no_filter` | `list_subs_all_no_filter` | residual | still above detector | no |
| src/application/subscription_admin/query.rs:264 | `list_subs_filters_by_uri_prefix` | `list_subs_filters_by_uri_prefix` | residual | no filler or module prefix to drop | no |
| src/application/subscription_admin/query.rs:291 | `sub_stats_returns_snapshot` | `sub_stats_snapshot` | kept | filler/module prefix only | no |
| src/application/subscription_admin/query.rs:314 | `sub_stats_unknown_returns_sub_not_found` | `sub_stats_unknown_sub_not_found` | residual | still above detector | no |
| src/application/subscription_admin/query.rs:325 | `daemon_stats_aggregates_lane_counters` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/query.rs:352 | `list_subs_returns_empty_when_registry_is_empty` | `list_subs_empty_registry_empty` | residual | still above detector | no |
| src/application/subscription_admin/query.rs:359 | `daemon_stats_returns_zero_when_registry_is_empty` | `daemon_stats_zero_registry_empty` | residual | still above detector | no |
| src/application/subscription_admin/query.rs:367 | `list_subs_with_unmatched_prefix_returns_empty_set` | `list_subs_unmatched_prefix_empty_set` | residual | still above detector | no |
| src/application/subscription_admin/query.rs:390 | `summary_kind_str_returns_lowercase_label` | `summary_kind_str_lowercase_label` | residual | still above detector | no |
| src/application/subscription_admin/query.rs:405 | `summary_kind_str_covers_every_resource_kind` | `summary_kind_str_covers_every_resource_kind` | residual | no filler or module prefix to drop | no |
| src/application/subscription_admin/replay.rs:71 | `replay_clamps_cursor_to_live_position` | `clamps_cursor_live_position` | residual | still above detector | no |
| src/application/subscription_admin/replay.rs:103 | `replay_unknown_returns_sub_not_found` | `unknown_sub_not_found` | residual | still above detector | no |
| src/application/subscription_admin/replay.rs:116 | `replay_at_zero_cursor_is_a_noop` | `at_zero_cursor_noop` | residual | still above detector | no |
| src/application/subscription_admin/subscribe.rs:243 | `subscribe_returns_sub_id_and_canonical_uri` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:270 | `subscribe_with_auto_close_carries_grace_ms` | `auto_close_carries_grace_ms` | residual | still above detector | no |
| src/application/subscription_admin/subscribe.rs:287 | `subscribe_invalid_uri_returns_invalid_argument` | `invalid_uri_invalid_argument` | residual | still above detector | no |
| src/application/subscription_admin/subscribe.rs:304 | `subscribe_invalid_regex_returns_invalid_argument` | `invalid_regex_invalid_argument` | residual | still above detector | no |
| src/application/subscription_admin/subscribe.rs:321 | `subscribe_with_lease_lifetime_carries_zero_grace_ms` | `lease_lifetime_carries_zero_grace_ms` | residual | still above detector | no |
| src/application/subscription_admin/subscribe.rs:338 | `subscribe_with_drop_oldest_lag_policy_round_trips` | `drop_oldest_lag_policy_round_trips` | residual | still above detector | no |
| src/application/subscription_admin/subscribe.rs:355 | `subscribe_with_block_slow_lag_policy_round_trips` | `block_slow_lag_policy_round_trips` | residual | still above detector | no |
| src/application/subscription_admin/subscribe.rs:372 | `subscribe_carries_canonical_uri_after_query_strip` | `carries_canonical_uri_after_query_strip` | residual | still above detector | no |
| src/application/subscription_admin/subscribe.rs:389 | `subscribe_command_uri_succeeds` | `command_uri_succeeds` | kept | filler/module prefix only | no |
| src/application/subscription_admin/subscribe.rs:406 | `subscribe_transfer_uri_succeeds` | `transfer_uri_succeeds` | kept | filler/module prefix only | no |
| src/application/subscription_admin/subscribe.rs:423 | `subscribe_session_uri_succeeds` | `session_uri_succeeds` | kept | filler/module prefix only | no |
| src/application/subscription_admin/subscribe.rs:440 | `subscribe_forward_uri_succeeds` | `forward_uri_succeeds` | kept | filler/module prefix only | no |
| src/application/subscription_admin/subscribe.rs:457 | `subscribe_max_subs_total_returns_typed_error` | `max_subs_total_typed_error` | residual | still above detector | no |
| src/application/subscription_admin/subscribe.rs:499 | `subscribe_max_subs_uri_cap_returns_typed_error` | `max_subs_uri_cap_typed_error` | residual | still above detector | no |
| src/application/subscription_admin/subscribe.rs:569 | `inline_push_false_default_keeps_lane_opt_out` | `inline_push_false_default_keeps_lane_opt_out` | residual | no filler or module prefix to drop | no |
| src/application/subscription_admin/subscribe.rs:586 | `inline_push_true_with_capability_sets_lane_gate` | `inline_push_true_capability_sets_lane_gate` | residual | still above detector | no |
| src/application/subscription_admin/subscribe.rs:605 | `inline_push_true_without_capability_silently_falls_back` | `inline_push_true_without_capability_silently_falls_back` | residual | no filler or module prefix to drop | no |
| src/application/subscription_admin/subscribe.rs:680 | `subscribe_unknown_shell_is_refused_sync` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:685 | `subscribe_unknown_shell_is_refused` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:696 | `subscribe_unknown_command_is_refused_sync` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:701 | `subscribe_unknown_command_is_refused` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:715 | `subscribe_unknown_transfer_is_refused_sync` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:720 | `subscribe_unknown_transfer_is_refused` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:734 | `subscribe_unknown_session_is_refused_sync` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:739 | `subscribe_unknown_session_is_refused` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:753 | `refused_sub_open_leaves_no_lane_and_no_debouncer_sync` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:758 | `refused_sub_open_leaves_no_lane_and_no_debouncer` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:787 | `refused_then_created_resource_can_be_subscribed` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:802 | `forward_serial_and_rsync_stay_permissive_sync` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:807 | `forward_serial_and_rsync_stay_permissive` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:823 | `completed_command_row_is_accepted_sync` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:828 | `completed_command_row_is_accepted` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:858 | `completed_transfer_row_is_accepted_sync` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:863 | `completed_transfer_row_is_accepted` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:945 | `auto_close_lane_is_reaped_after_grace_window_sync` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:950 | `auto_close_lane_is_reaped_after_grace_window` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:965 | `lease_lane_outlives_its_ttl_sync` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:970 | `lease_lane_outlives_its_ttl` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:987 | `auto_close_activity_extends_the_grace_window_sync` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:992 | `auto_close_activity_extends_the_grace_window` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:1014 | `auto_close_zero_grace_closes_on_the_first_tick_sync` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:1019 | `auto_close_zero_grace_closes_on_the_first_tick` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:1034 | `lease_zero_ttl_closes_on_the_first_tick_sync` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:1039 | `lease_zero_ttl_closes_on_the_first_tick` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:1054 | `manual_lane_is_never_reaped_sync` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:1059 | `manual_lane_is_never_reaped` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:1075 | `close_after_expiry_returns_sub_not_found_sync` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/subscribe.rs:1080 | `close_after_expiry_returns_sub_not_found` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/toggle.rs:137 | `pause_resume_round_trip` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/toggle.rs:168 | `pause_unknown_returns_sub_not_found` | `pause_unknown_sub_not_found` | residual | still above detector | no |
| src/application/subscription_admin/toggle.rs:180 | `resume_unknown_returns_sub_not_found` | `resume_unknown_sub_not_found` | residual | still above detector | no |
| src/application/subscription_admin/toggle.rs:192 | `resume_of_a_paused_lane_notifies_once_with_its_sub_id` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/toggle.rs:222 | `resume_of_a_running_lane_does_not_notify` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/toggle.rs:244 | `resume_unknown_does_not_notify` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/toggle.rs:258 | `pause_idempotent_when_called_twice` | `pause_idempotent_called_twice` | residual | still above detector | no |
| src/application/subscription_admin/unsubscribe.rs:90 | `unsubscribe_closes_lane_and_returns_uri` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/unsubscribe.rs:123 | `unsubscribe_unknown_returns_sub_not_found` | - | residual | cited in doc/arch | yes |
| src/application/subscription_admin/unsubscribe.rs:135 | `unsubscribe_outcome_carries_uri_when_lane_known` | - | residual | cited in doc/arch | yes |
| src/composition/embed.rs:417 | `wire_embed_transport_handshakes_successfully` | `wire_embed_transport_handshakes_successfully` | residual | no filler or module prefix to drop | no |
| src/composition/embed.rs:424 | `duplex_buffer_constant_matches_transport` | `duplex_buffer_constant_matches_transport` | residual | no filler or module prefix to drop | no |
| src/composition/embed.rs:429 | `synthesised_session_id_is_uuid_shaped` | `synthesised_session_id_uuid_shaped` | residual | still above detector | no |
| src/composition/prod.rs:232 | `build_use_cases_inner` | - | residual | production name (017 scope) | yes |
| src/composition/prod.rs:952 | `production_wiring_stops_the_debouncer_when_the_last_lane_closes_sync` | - | residual | cited in doc/arch | yes |
| src/composition/prod.rs:957 | `production_wiring_stops_the_debouncer_when_the_last_lane_closes` | - | residual | cited in doc/arch | yes |
| src/embed/cli.rs:365 | `parse_daemon_no_flags` | `parse_daemon_no_flags` | residual | no filler or module prefix to drop | no |
| src/embed/cli.rs:371 | `parse_daemon_with_overrides` | `parse_daemon_overrides` | kept | filler/module prefix only | no |
| src/embed/cli.rs:408 | `parse_run_no_auto_disconnect` | `parse_run_no_auto_disconnect` | residual | no filler or module prefix to drop | no |
| src/embed/cli.rs:427 | `parse_run_with_key_and_port` | `parse_run_key_and_port` | residual | still above detector | no |
| src/embed/cli.rs:443 | `parse_shell_with_dimensions` | `parse_shell_dimensions` | kept | filler/module prefix only | no |
| src/embed/cli.rs:458 | `parse_shell_default_dimensions` | `parse_shell_default_dimensions` | residual | no filler or module prefix to drop | no |
| src/embed/cli.rs:470 | `rejects_missing_subcommand` | `rejects_missing_subcommand` | residual | no filler or module prefix to drop | no |
| src/embed/cli.rs:476 | `rejects_unknown_subcommand` | `rejects_unknown_subcommand` | residual | no filler or module prefix to drop | no |
| src/embed/cli.rs:482 | `run_requires_host_and_user` | `run_requires_host_and_user` | residual | no filler or module prefix to drop | no |
| src/embed/cli.rs:490 | `flag_value_parse_error_surfaces` | `flag_value_parse_error_surfaces` | residual | no filler or module prefix to drop | no |
| src/embed/cli.rs:496 | `flag_without_value_surfaces` | `flag_without_value_surfaces` | residual | no filler or module prefix to drop | no |
| src/embed/cli.rs:520 | `help_text_mentions_each_subcommand` | `help_text_mentions_each_subcommand` | residual | no filler or module prefix to drop | no |
| src/embed/dispatcher.rs:727 | `expect_empty_result_accepts_empty_and_reports_other_variants` | - | residual | cited in doc/arch | yes |
| src/embed/dispatcher.rs:736 | `op_to_tool_name_table` | `op_tool_name_table` | residual | still above detector | no |
| src/embed/dispatcher.rs:767 | `connect_arguments_serialise_required_fields` | `connect_arguments_serialise_required_fields` | residual | no filler or module prefix to drop | no |
| src/embed/dispatcher.rs:777 | `exec_arguments_include_pty_flag_when_set` | `exec_arguments_include_pty_flag_set` | residual | still above detector | no |
| src/embed/dispatcher.rs:791 | `shell_open_arguments_include_dimensions` | `shell_open_arguments_include_dimensions` | residual | no filler or module prefix to drop | no |
| src/embed/dispatcher.rs:807 | `shell_write_arguments_have_input_field` | `shell_write_arguments_have_input_field` | residual | no filler or module prefix to drop | no |
| src/embed/dispatcher.rs:818 | `shell_key_arguments_optionally_include_repeat` | `shell_key_arguments_optionally_include_repeat` | residual | no filler or module prefix to drop | no |
| src/embed/dispatcher.rs:830 | `upload_arguments_have_local_and_remote` | `upload_arguments_have_local_and_remote` | residual | no filler or module prefix to drop | no |
| src/embed/dispatcher.rs:856 | `download_arguments_match_upload_shape` | `download_arguments_match_upload_shape` | residual | no filler or module prefix to drop | no |
| src/embed/dispatcher.rs:876 | `upload_arguments_carry_resume_and_verify_when_set` | `upload_arguments_carry_resume_and_verify_set` | residual | still above detector | no |
| src/embed/dispatcher.rs:893 | `download_arguments_carry_resume_and_verify_when_set` | `download_arguments_carry_resume_and_verify_set` | residual | still above detector | no |
| src/embed/dispatcher.rs:909 | `cancel_arguments_carry_command_id` | `cancel_arguments_carry_command_id` | residual | no filler or module prefix to drop | no |
| src/embed/dispatcher.rs:922 | `disconnect_arguments_carry_session_id` | `disconnect_arguments_carry_session_id` | residual | no filler or module prefix to drop | no |
| src/embed/dispatcher.rs:935 | `subscribe_op_returns_no_tool_call_arguments` | `subscribe_op_no_tool_call_arguments` | residual | still above detector | no |
| src/embed/dispatcher.rs:949 | `unsubscribe_op_returns_no_tool_call_arguments` | `unsubscribe_op_no_tool_call_arguments` | residual | still above detector | no |
| src/embed/dispatcher.rs:958 | `read_op_returns_no_tool_call_arguments` | `read_op_no_tool_call_arguments` | residual | still above detector | no |
| src/embed/dispatcher.rs:968 | `shutdown_op_returns_no_tool_call_arguments` | `shutdown_op_no_tool_call_arguments` | residual | still above detector | no |
| src/embed/dispatcher.rs:974 | `dispatch_outcome_continue_default` | `dispatch_outcome_continue_default` | residual | no filler or module prefix to drop | no |
| src/embed/dispatcher.rs:984 | `ack_ids_for_connect_reads_session_id_from_structured_content` | `ack_ids_connect_reads_session_id_from_structured_content` | residual | still above detector | no |
| src/embed/dispatcher.rs:994 | `ack_ids_for_exec_reads_command_id_from_structured_content` | `ack_ids_exec_reads_command_id_from_structured_content` | residual | still above detector | no |
| src/embed/dispatcher.rs:1010 | `ack_ids_for_shell_open_reads_shell_id_from_structured_content` | `ack_ids_shell_open_reads_shell_id_from_structured_content` | residual | still above detector | no |
| src/embed/dispatcher.rs:1028 | `ack_ids_for_upload_and_download_read_transfer_id_from_structured_content` | `ack_ids_upload_and_download_read_transfer_id_from_structured_content` | residual | still above detector | no |
| src/embed/dispatcher.rs:1059 | `ack_ids_for_falls_back_to_none_on_missing_or_mistyped_key` | `ack_ids_falls_back_none_on_missing_or_mistyped_key` | residual | still above detector | no |
| src/embed/dispatcher.rs:1068 | `ack_ids_for_non_minting_ops_stay_all_none` | `ack_ids_non_minting_ops_stay_all_none` | residual | still above detector | no |
| src/embed/dispatcher.rs:1086 | `ack_from_result_builds_populated_ack_event` | `ack_from_result_builds_populated_ack_event` | residual | no filler or module prefix to drop | no |
| src/embed/duplex_transport.rs:243 | `embed_client_info_has_implementation_name` | `embed_client_info_has_implementation_name` | residual | no filler or module prefix to drop | no |
| src/embed/duplex_transport.rs:250 | `client_capabilities_advertise_ssh_inline_push` | `client_capabilities_advertise_ssh_inline_push` | residual | no filler or module prefix to drop | no |
| src/embed/duplex_transport.rs:264 | `embed_client_info_names_the_embedded_revision` | - | residual | cited in doc/arch | yes |
| src/embed/duplex_transport.rs:270 | `duplex_pair_has_documented_buffer` | `pair_has_documented_buffer` | residual | still above detector | no |
| src/embed/event_mux.rs:454 | `drain_writes_each_event_as_one_line` | `drain_writes_each_event_as_one_line` | residual | no filler or module prefix to drop | no |
| src/embed/event_mux.rs:486 | `drain_remaining_flushes_buffered_events_and_closes_rx` | `drain_remaining_flushes_buffered_events_and_closes_rx` | residual | no filler or module prefix to drop | no |
| src/embed/event_mux.rs:508 | `heartbeat_emits_after_interval` | `heartbeat_emits_after_interval` | residual | no filler or module prefix to drop | no |
| src/embed/event_mux.rs:526 | `daemon_stats_emits_zero_baseline` | `daemon_stats_emits_zero_baseline` | residual | no filler or module prefix to drop | no |
| src/embed/event_mux.rs:549 | `embed_client_advertises_identity` | `embed_client_advertises_identity` | residual | no filler or module prefix to drop | no |
| src/embed/event_mux.rs:557 | `shared_client_wraps_in_arc` | `shared_client_wraps_in_arc` | residual | no filler or module prefix to drop | no |
| src/embed/event_mux.rs:566 | `embed_client_default_constructs` | `embed_client_default_constructs` | residual | no filler or module prefix to drop | no |
| src/embed/event_mux.rs:615 | `inline_push_event_parses_valid_params` | `inline_push_event_parses_valid_params` | residual | no filler or module prefix to drop | no |
| src/embed/event_mux.rs:640 | `inline_push_event_emits_err_on_missing_param` | `inline_push_event_emits_err_on_missing_param` | residual | no filler or module prefix to drop | no |
| src/embed/event_mux.rs:659 | `inline_push_event_emits_err_when_params_absent` | `inline_push_event_emits_err_params_absent` | residual | still above detector | no |
| src/embed/event_mux.rs:670 | `translates_ssh_output_to_inline_push_event_when_relay_enabled` | `translates_ssh_output_inline_push_event_relay_enabled` | residual | still above detector | no |
| src/embed/event_mux.rs:687 | `drops_ssh_output_silently_when_relay_disabled` | `drops_ssh_output_silently_relay_disabled` | residual | still above detector | no |
| src/embed/event_mux.rs:699 | `emits_error_event_on_missing_param_via_translate` | `emits_error_event_on_missing_param_via_translate` | residual | no filler or module prefix to drop | no |
| src/embed/event_mux.rs:717 | `default_client_reports_the_embedded_revision` | - | residual | cited in doc/arch | yes |
| src/embed/event_mux.rs:726 | `env_truthy_parsing_matches_existing_convention` | `env_truthy_parsing_matches_existing_convention` | residual | no filler or module prefix to drop | no |
| src/embed/formatter.rs:323 | `encode_ack_session_round_trip` | `encode_ack_session_round_trip` | residual | no filler or module prefix to drop | no |
| src/embed/formatter.rs:331 | `encode_omits_none_fields` | `encode_omits_none_fields` | residual | no filler or module prefix to drop | no |
| src/embed/formatter.rs:338 | `encode_err_carries_code_and_reason` | `encode_err_carries_code_and_reason` | residual | no filler or module prefix to drop | no |
| src/embed/formatter.rs:383 | `encode_completed_omits_cancelled_when_false` | `encode_completed_omits_cancelled_false` | residual | still above detector | no |
| src/embed/formatter.rs:395 | `encode_completed_includes_cancelled_when_true` | `encode_completed_includes_cancelled_true` | residual | still above detector | no |
| src/embed/formatter.rs:464 | `serializes_inline_push_with_all_fields` | `serializes_inline_push_all_fields` | residual | still above detector | no |
| src/embed/formatter.rs:486 | `round_trips_inline_push_via_serde` | `round_trips_inline_push_via_serde` | residual | no filler or module prefix to drop | no |
| src/embed/formatter.rs:536 | `encode_resource_closed_event` | `encode_resource_closed_event` | residual | no filler or module prefix to drop | no |
| src/embed/formatter.rs:558 | `encode_daemon_stats_event` | `encode_daemon_stats_event` | residual | no filler or module prefix to drop | no |
| src/embed/formatter.rs:572 | `writer_appends_newline_and_flushes` | `writer_appends_newline_and_flushes` | residual | no filler or module prefix to drop | no |
| src/embed/formatter.rs:583 | `writer_concatenates_multiple_events` | `writer_concatenates_multiple_events` | residual | no filler or module prefix to drop | no |
| src/embed/formatter.rs:594 | `writer_shutdown_is_idempotent` | `writer_shutdown_idempotent` | residual | still above detector | no |
| src/embed/parser.rs:494 | `parses_every_op_variant` | `parses_every_op_variant` | residual | no filler or module prefix to drop | no |
| src/embed/parser.rs:527 | `parses_upload_with_resume_and_verify_flags` | `parses_upload_resume_and_verify_flags` | residual | still above detector | no |
| src/embed/parser.rs:543 | `parses_download_with_resume_and_verify_flags` | `parses_download_resume_and_verify_flags` | residual | still above detector | no |
| src/embed/parser.rs:560 | `upload_without_resume_field_defaults_to_none` | `upload_without_resume_field_defaults_none` | residual | still above detector | no |
| src/embed/parser.rs:574 | `invalid_json_does_not_kill_reader` | `invalid_json_not_kill_reader` | residual | still above detector | no |
| src/embed/parser.rs:585 | `unknown_op_is_invalid_op` | `unknown_op_invalid_op` | residual | still above detector | no |
| src/embed/parser.rs:596 | `line_too_long_yields_error` | `line_too_long_yields_error` | residual | no filler or module prefix to drop | no |
| src/embed/parser.rs:608 | `blank_lines_are_skipped` | `blank_lines_skipped` | kept | filler/module prefix only | no |
| src/embed/parser.rs:618 | `correlation_id_round_trips` | `correlation_id_round_trips` | residual | no filler or module prefix to drop | no |
| src/embed/parser.rs:629 | `correlation_id_absent_yields_none` | `correlation_id_absent_yields_none` | residual | no filler or module prefix to drop | no |
| src/embed/parser.rs:640 | `subscribe_with_full_payload` | `subscribe_full_payload` | kept | filler/module prefix only | no |
| src/embed/parser.rs:662 | `shell_open_defaults_apply` | `shell_open_defaults_apply` | residual | no filler or module prefix to drop | no |
| src/embed/parser.rs:680 | `cr_lf_terminator_supported` | `cr_lf_terminator_supported` | residual | no filler or module prefix to drop | no |
| src/embed/signals.rs:136 | `wait_for_drain_resolves_when_done_first` | `wait_drain_resolves_done_first` | residual | still above detector | no |
| src/embed/signals.rs:142 | `wait_for_drain_times_out_on_stuck_future` | `wait_drain_times_out_on_stuck_future` | residual | still above detector | no |
| src/embed/signals.rs:149 | `signal_listener_cancels_on_external_token_cancel` | `signal_listener_cancels_on_external_token_cancel` | residual | no filler or module prefix to drop | no |
| src/embed/signals.rs:158 | `grace_timeout_displays_message` | `grace_timeout_displays_message` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/error_detail.rs:115 | `detail_for_policy_max` | - | residual | production name (017 scope) | yes |
| src/infra/mcp/error_detail.rs:140 | `detail_for_policy_lag` | - | residual | production name (017 scope) | yes |
| src/infra/mcp/error_detail.rs:221 | `detail_for_truncated_source` | - | residual | production name (017 scope) | yes |
| src/infra/mcp/error_detail.rs:275 | `detail_for_inline_push` | - | residual | production name (017 scope) | yes |
| src/infra/mcp/leak_warn_bridge.rs:223 | `severity_label_maps_warn_and_kill` | `severity_label_maps_warn_and_kill` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/leak_warn_bridge.rs:229 | `progress_value_round_trips_small_counts` | `progress_value_round_trips_small_counts` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/leak_warn_bridge.rs:235 | `handle_noop_carries_no_task` | `handle_noop_carries_no_task` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/leak_warn_bridge.rs:242 | `handle_shutdown_is_idempotent_when_noop` | `handle_shutdown_idempotent_noop` | residual | still above detector | no |
| src/infra/mcp/leak_warn_bridge.rs:248 | `bridge_with_disabled_emitter_returns_noop` | `bridge_disabled_emitter_noop` | residual | still above detector | no |
| src/infra/mcp/leak_warn_bridge.rs:259 | `pump_exits_when_token_flipped` | `pump_exits_token_flipped` | residual | still above detector | no |
| src/infra/mcp/leak_warn_bridge.rs:270 | `alert_drains_when_emitter_disabled_and_handle_is_noop` | `alert_drains_emitter_disabled_and_handle_noop` | residual | still above detector | no |
| src/infra/mcp/render/serial.rs:118 | `serial_send_key_render` | - | residual | production name (017 scope) | yes |
| src/infra/mcp/render/serial.rs:150 | `serial_list_ports_render` | - | residual | production name (017 scope) | yes |
| src/infra/mcp/render/serial.rs:169 | `serial_list_open_render` | - | residual | production name (017 scope) | yes |
| src/infra/mcp/tool_router.rs:2066 | `ssh_shell_wait_for` | - | residual | production name (017 scope) | yes |
| src/infra/mcp/tool_router.rs:4199 | `supported_protocol_versions` | - | residual | production name (017 scope) | yes |
| src/infra/mcp/tool_router.rs:4342 | `lifecycle_from_args_returns_none_when_both_unset` | `lifecycle_from_args_none_both_unset` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4347 | `lifecycle_from_args_carries_release_when_no_subs` | `lifecycle_from_args_carries_release_no_subs` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4355 | `lifecycle_from_args_carries_grace_ms_only` | `lifecycle_from_args_carries_grace_ms_only` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:4363 | `lifecycle_from_args_carries_both_overrides` | `lifecycle_from_args_carries_both_overrides` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:4370 | `filter_from_str_none_for_empty` | `filter_from_str_none_empty` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4382 | `filter_from_str_regex_for_non_empty` | `filter_from_str_regex_non_empty` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4391 | `lifetime_from_args_default_is_manual` | `lifetime_from_args_default_manual` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4400 | `lifetime_from_args_auto_close_uses_grace_ms` | `lifetime_from_args_auto_close_uses_grace_ms` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:4409 | `lifetime_from_args_lease_uses_ttl_secs` | `lifetime_from_args_lease_uses_ttl_secs` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:4418 | `parse_address_with_explicit_port` | `parse_address_explicit_port` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4425 | `parse_address_defaults_to_22_when_no_port` | `parse_address_defaults_22_no_port` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4432 | `parse_address_rejects_non_numeric_port` | `parse_address_rejects_non_numeric_port` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:4438 | `parse_human_bytes_handles_kb_mb_gb` | `parse_human_bytes_handles_kb_mb_gb` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:4449 | `parse_human_bytes_rejects_garbage` | `parse_human_bytes_rejects_garbage` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:4465 | `classifies_invalid_argument_with_known_tag_to_specific_code` | `classifies_invalid_argument_known_tag_specific_code` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4474 | `classifies_invalid_argument_without_tag_to_generic_code` | `classifies_invalid_argument_without_tag_generic_code` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4482 | `classifies_transport_with_known_tag_to_specific_code` | `classifies_transport_known_tag_specific_code` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4490 | `classifies_transport_without_tag_falls_back_to_transport_error` | `classifies_transport_without_tag_falls_back_transport_error` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4498 | `classifies_sftp_with_known_tag_to_specific_code` | `classifies_sftp_known_tag_specific_code` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4509 | `classifies_sftp_without_tag_falls_back_to_sftp_error` | `classifies_sftp_without_tag_falls_back_sftp_error` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4517 | `classify_error_strips_tag_from_reason` | `classify_error_strips_tag_from_reason` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:4527 | `classify_error_ignores_unknown_tags_in_invalid_argument` | `classify_error_ignores_unknown_tags_in_invalid_argument` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:4535 | `classify_error_promotes_feature_disabled_tag` | `classify_error_promotes_feature_disabled_tag` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:4551 | `classify_error_promotes_forward_failed_tag` | `classify_error_promotes_forward_failed_tag` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:4566 | `classify_error_promotes_local_not_file_tag` | `classify_error_promotes_local_not_file_tag` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:4580 | `classify_error_promotes_remote_metadata_error_tag` | `classify_error_promotes_remote_metadata_error_tag` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:4630 | `structured_content_mirrors_text_for_ssh_connect_ok` | `structured_content_mirrors_text_ssh_connect_ok` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4658 | `structured_content_mirrors_text_for_ssh_execute_started` | `structured_content_mirrors_text_ssh_execute_started` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4677 | `structured_content_mirrors_text_for_ssh_shell_open` | `structured_content_mirrors_text_ssh_shell_open` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4705 | `structured_error_carries_code_and_reason` | `structured_error_carries_code_and_reason` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:4757 | `not_found_error_includes_closest_matches` | `not_found_error_includes_closest_matches` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:4781 | `not_found_error_omits_suggestions_when_repo_empty` | `not_found_error_omits_suggestions_repo_empty` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4834 | `shell_open_includes_initial_buffer_when_data_arrives` | `shell_open_includes_initial_buffer_data_arrives` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4844 | `shell_open_omits_initial_buffer_when_silent` | `shell_open_omits_initial_buffer_silent` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4870 | `shell_open_truncates_initial_buffer_at_max_bytes` | `shell_open_truncates_initial_buffer_at_max_bytes` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:4904 | `idempotency_replay_does_not_invoke_callback` | `idempotency_replay_not_invoke_callback` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:4970 | `idempotency_absent_key_runs_callback_every_time` | `idempotency_absent_key_runs_callback_every_time` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:5006 | `idempotency_failed_response_is_not_cached` | `idempotency_failed_response_not_cached` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:5050 | `supported_versions_stop_at_2025_11_25` | - | residual | cited in doc/arch | yes |
| src/infra/mcp/tool_router.rs:5065 | `a_newer_client_is_negotiated_down_to_2025_11_25` | - | residual | cited in doc/arch | yes |
| src/infra/mcp/tool_router.rs:5090 | `capability_set_is_the_frozen_one` | - | residual | cited in doc/arch | yes |
| src/infra/mcp/tool_router.rs:5105 | `initialize_advertises_experimental_ssh_inline_push` | - | residual | cited in doc/arch | yes |
| src/infra/mcp/tool_router.rs:5123 | `experimental_capabilities_carry_version_field` | `experimental_capabilities_carry_version_field` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:5138 | `server_capabilities_still_advertises_tools_and_resources` | - | residual | cited in doc/arch | yes |
| src/infra/mcp/tool_router.rs:5146 | `server_capabilities_keeps_prompts_capability` | - | residual | cited in doc/arch | yes |
| src/infra/mcp/tool_router.rs:5153 | `initialize_with_client_echo_records_capability` | `initialize_client_echo_records_capability` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:5180 | `initialize_without_client_echo_does_not_record` | `initialize_without_client_echo_not_record` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:5207 | `initialize_with_unknown_experimental_keys_ignored` | `initialize_unknown_experimental_keys_ignored` | residual | still above detector | no |
| src/infra/mcp/tool_router.rs:5282 | `sub_open_refusal_answers_per_kind_code_sync` | - | residual | cited in doc/arch | yes |
| src/infra/mcp/tool_router.rs:5287 | `sub_open_refusal_answers_per_kind_code` | - | residual | cited in doc/arch | yes |
| src/infra/mcp/tool_router.rs:5319 | `sub_open_refusal_renders_per_kind_code` | - | residual | cited in doc/arch | yes |
| src/infra/mcp/tool_router.rs:5350 | `refused_sub_open_is_not_cached_under_its_idempotency_key_sync` | - | residual | cited in doc/arch | yes |
| src/infra/mcp/tool_router.rs:5355 | `refused_sub_open_is_not_cached_under_its_idempotency_key` | - | residual | cited in doc/arch | yes |
| src/infra/mcp/tool_router.rs:5604 | `run_reused_session_stays_connected_sync` | - | residual | cited in doc/arch | yes |
| src/infra/mcp/tool_router.rs:5609 | `run_reused_session_stays_connected` | `run_reused_session_stays_connected` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:5639 | `run_created_session_disconnects_sync` | - | residual | cited in doc/arch | yes |
| src/infra/mcp/tool_router.rs:5644 | `run_created_session_disconnects` | `run_created_session_disconnects` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:5667 | `run_reused_session_renders_disconnected_false_sync` | `run_reused_session_renders_disconnected_false_sync` | residual | no filler or module prefix to drop | no |
| src/infra/mcp/tool_router.rs:5672 | `run_reused_session_renders_disconnected_false` | - | residual | cited in doc/arch | yes |

## Module-redundant subject prefixes

Prefix = leading file-stem token(s). Only where a kept row uses one.

| Module | Redundant prefix |
|---|---|
| `src/application/subscription_admin/subscribe.rs` | `subscribe` |

The remaining kept rows are filler-only; the rest of the modules keep the
subject words because the file stem does not match the name prefix.

## Outcome

- rows=284 kept=9 residual=275 (11 production names from 017, 77 cited, 87
  with no filler or module prefix to drop, 100 still above the detector).
- `name.hard-to-describe`: 887 -> 878 total, 284 -> 275 non-adapter.
- `name.vague` 16 -> 16; `no-abbreviation` 693 -> 693.
- `target/census/check_rule.py`: rows kept=9 violations=0; `--diff` renamed=9
  violations=0.
- `make gates` green (lib 2465 passed, integration 2728 passed); `make dev &&
  make tools-export-check` unchanged; full `speckit verify` 184 passed, 0
  failed, 0 unbound; `speckit validate --offline` twice exit 0; `speckit
  missing` no new item.
