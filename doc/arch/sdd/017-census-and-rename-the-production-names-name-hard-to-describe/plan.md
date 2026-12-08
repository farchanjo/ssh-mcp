# Implementation Plan: Census And Rename The Production Names

## Overview

About 367 production names; a census; renames with reference updates. Wire
names stay, compound functions are a recorded decision, and every citation
moves with a rename. Tests that call a renamed item change; other test names
are slice 018. ADR 0021 records the policy; ADR 0015 the program.

## Detector measurement

`speckit explain name.hard-to-describe`: "a name is easy to say and to spell";
the purpose names "a long or underscored name". Samples: `shell_max_buffer_size`
(4 words), `record_then_peer_has` (4), `forget_peer_removes_state` (4). A
rename experiment in the census confirms the class; a one-word name with no
underscore is the target.

## Census

`speckit validate --offline --full` emits one line per name:

```
info <file> name.hard-to-describe [D-05]: name is hard to say or to spell <file>:L1
```

For each production finding record kind, wire reach and decision. Production
split by layer: `domain/` 1, `ports/` 19, `application/` 129, `adapters/`
842 (about 300 production), `infra/` 190, `embed/` 90, `composition/` 8.

Decision rules:

- **Wire** (tool, argument, response key, resource URI, serde field): residual
  with the wire reason.
- **Non-wire**: rename shorter; `findReferences` updates every site.
- **Compound function**: split only when the split is a clear win; otherwise
  rename or residual with the reason.
- A new name must not be an abbreviation (`no-abbreviation`) or a vague word
  (`name.vague`).

## Gate

The gate is the 016 plan's (`doc/arch/sdd/016-census-and-resolve-the-sixty-module-shallow-findings-fold-a/plan.md`); every renamed citation is requalified in the same commit.

## File Map

| File | Requirement |
| --- | --- |
| the production files the census names | FR-001 to FR-003 |
| `doc/arch/adr/0021-...md`, `doc/arch/sdd/017-.../`, the feature file | FR-004 |

## Constitution

P-04/P-05 (wire), P-08 (port surface ADR), P-09 (en-US), D-05 (names),
D-12 (one slice), ADR 0015 (program).

## Rollback

Revert the renames; each is reference-complete in its commit.

## Open Decisions

The census settles each name; the wire residual rule is fixed. A compound
split is accepted per case.

## Final Census

# Feature 017 production rename census (final)

Detector: function-like names only; `len >= 26` or `underscores >= 3`.
Line numbers are the baseline (pre-rename) finding positions. `residual` rows carry the reason class.

## Deviations from the review list

- `stat_local_zero` -> `stat_local_optional` (`stat_local_or_zero` has 3 underscores and still fires).
- `shell_initial_json` -> `shell_initial_structured` (`shell_open_initial_json` has 3 underscores; `_structured` is the shell.rs convention).
- `serial_*_render`, `collect_transfer_resources`, `build_use_cases_inner` and the four `detail_for_*` are restored old names; they keep 3 underscores and stay flagged as residuals.

| file:line | old | new | reason |
|---|---|---|---|
| src/adapters/config/env.rs:107 | `output_max_bytes_cap` | `output_bytes_cap` | renamed |
| src/adapters/config/env.rs:111 | `list_max_items_default` | `list_items_default` | renamed |
| src/adapters/config/env.rs:115 | `list_max_items_cap` | `list_items_cap` | renamed |
| src/adapters/config/env.rs:168 | `max_commands_per_session` | `command_limit` | renamed |
| src/adapters/config/env.rs:172 | `max_shells_per_session` | `shell_limit` | renamed |
| src/adapters/config/env.rs:176 | `max_transfers_per_session` | `transfer_limit` | renamed |
| src/adapters/config/env.rs:180 | `max_rsync_per_session` | `rsync_limit` | renamed |
| src/adapters/config/env.rs:95 | `shell_max_buffer_size` | `shell_buffer_cap` | renamed |
| src/adapters/config/env.rs:99 | `command_max_buffer_size` | `command_buffer_cap` | renamed |
| src/adapters/config/internal/mod.rs:1003 | `resolve_replay_window_bytes` | `replay_window_bytes` | renamed |
| src/adapters/config/internal/mod.rs:1014 | `resolve_sub_leak_risk_warn_s` | `leak_warn_secs` | renamed |
| src/adapters/config/internal/mod.rs:1025 | `resolve_sub_leak_risk_kill_s` | `leak_kill_secs` | renamed |
| src/adapters/config/internal/mod.rs:1116 | `resolve_ndjson_line_max` | `ndjson_line_max` | renamed |
| src/adapters/config/internal/mod.rs:1126 | `resolve_heartbeat_interval_s` | `heartbeat_interval_secs` | renamed |
| src/adapters/config/internal/mod.rs:1136 | `resolve_daemon_stats_interval_s` | `stats_interval_secs` | renamed |
| src/adapters/config/internal/mod.rs:1146 | `resolve_grace_hard_timeout_s` | `grace_hard_secs` | renamed |
| src/adapters/config/internal/mod.rs:1175 | `resolve_inline_push_daemon_relay` | `inline_daemon_relay` | renamed |
| src/adapters/config/internal/mod.rs:1189 | `is_inline_push_relay_truthy` | `inline_relay_truthy` | renamed |
| src/adapters/config/internal/mod.rs:1206 | `resolve_inline_push_max_bytes_per_notify` | `inline_notify_cap` | renamed |
| src/adapters/config/internal/mod.rs:1227 | `clamp_inline_push_max_bytes` | `clamp_inline_bytes` | renamed |
| src/adapters/config/internal/mod.rs:447 | `resolve_inactivity_timeout` | `inactivity_timeout` | renamed |
| src/adapters/config/internal/mod.rs:481 | `resolve_skip_host_key_check` | `skip_hostkey_check` | renamed |
| src/adapters/config/internal/mod.rs:493 | `resolve_known_hosts_path` | `known_hosts_path` | renamed |
| src/adapters/config/internal/mod.rs:510 | `resolve_command_cleanup_ttl` | `command_cleanup_ttl` | renamed |
| src/adapters/config/internal/mod.rs:576 | `resolve_shell_inactivity_ttl` | `shell_inactivity_ttl` | renamed |
| src/adapters/config/internal/mod.rs:598 | `resolve_shell_max_buffer_size` | `shell_buffer_cap` | renamed |
| src/adapters/config/internal/mod.rs:624 | `resolve_command_max_buffer_size` | `command_buffer_cap` | renamed |
| src/adapters/config/internal/mod.rs:640 | `resolve_transfer_cleanup_ttl` | `transfer_cleanup_ttl` | renamed |
| src/adapters/config/internal/mod.rs:653 | `resolve_output_default_bytes` | `output_default_bytes` | renamed |
| src/adapters/config/internal/mod.rs:662 | `resolve_output_max_bytes_cap` | `output_bytes_cap` | renamed |
| src/adapters/config/internal/mod.rs:671 | `resolve_list_max_items_default` | `list_items_default` | renamed |
| src/adapters/config/internal/mod.rs:680 | `resolve_list_max_items_cap` | `list_items_cap` | renamed |
| src/adapters/config/internal/mod.rs:692 | `resolve_command_broadcast_cap` | `command_broadcast_cap` | renamed |
| src/adapters/config/internal/mod.rs:707 | `resolve_shell_broadcast_cap` | `shell_broadcast_cap` | renamed |
| src/adapters/config/internal/mod.rs:721 | `resolve_transfer_broadcast_cap` | `transfer_broadcast_cap` | renamed |
| src/adapters/config/internal/mod.rs:736 | `resolve_session_broadcast_cap` | `session_broadcast_cap` | renamed |
| src/adapters/config/internal/mod.rs:752 | `resolve_forward_broadcast_cap` | `forward_broadcast_cap` | renamed |
| src/adapters/config/internal/mod.rs:765 | `resolve_notify_debounce_ms` | `notify_debounce_ms` | renamed |
| src/adapters/config/internal/mod.rs:778 | `resolve_notify_force_flush_ms` | `force_flush_ms` | renamed |
| src/adapters/config/internal/mod.rs:801 | `resolve_notify_flush_bytes` | `notify_flush_bytes` | renamed |
| src/adapters/config/internal/mod.rs:849 | `resolve_notify_keepalive_s` | `notify_keepalive_secs` | renamed |
| src/adapters/config/internal/mod.rs:864 | `resolve_notify_flush_now_min_ms` | `flush_now_ms` | renamed |
| src/adapters/config/internal/mod.rs:880 | `resolve_resource_read_max_bytes` | `resource_read_cap` | renamed |
| src/adapters/config/internal/mod.rs:902 | `resolve_inline_push_coalesce_ms` | `inline_coalesce_ms` | renamed |
| src/adapters/config/internal/mod.rs:917 | `resolve_peer_gc_interval_s` | `peer_gc_interval` | renamed |
| src/adapters/config/internal/mod.rs:951 | `resolve_max_subs_per_uri` | `subs_uri_cap` | renamed |
| src/adapters/config/internal/mod.rs:961 | `resolve_max_subs_total` | `subs_total_cap` | renamed |
| src/adapters/config/internal/mod.rs:974 | `resolve_lag_policy_default` | `lag_policy_default` | renamed |
| src/adapters/config/internal/mod.rs:983 | `resolve_bp_block_timeout_ms` | `block_timeout_ms` | renamed |
| src/adapters/config/internal/mod.rs:993 | `resolve_filter_regex_max` | `filter_regex_max` | renamed |
| src/adapters/config/memory.rs:133 | `with_command_cleanup_ttl` | `with_command_ttl` | renamed |
| src/adapters/config/memory.rs:140 | `with_transfer_cleanup_ttl` | `with_transfer_ttl` | renamed |
| src/adapters/config/memory.rs:147 | `with_shell_inactivity_ttl` | `with_shell_ttl` | renamed |
| src/adapters/config/memory.rs:154 | `with_shell_max_buffer_size` | `with_shell_bytes` | renamed |
| src/adapters/config/memory.rs:161 | `with_command_max_buffer_size` | `with_command_bytes` | renamed |
| src/adapters/config/memory.rs:168 | `with_output_default_bytes` | `with_output_default` | renamed |
| src/adapters/config/memory.rs:175 | `with_output_max_bytes_cap` | `with_output_bytes` | renamed |
| src/adapters/config/memory.rs:182 | `with_list_max_items_default` | `with_list_default` | renamed |
| src/adapters/config/memory.rs:189 | `with_list_max_items_cap` | `with_list_cap` | renamed |
| src/adapters/config/memory.rs:196 | `with_command_broadcast_cap` | `with_command_broadcast` | renamed |
| src/adapters/config/memory.rs:203 | `with_shell_broadcast_cap` | `with_shell_broadcast` | renamed |
| src/adapters/config/memory.rs:210 | `with_transfer_broadcast_cap` | `with_transfer_broadcast` | renamed |
| src/adapters/config/memory.rs:217 | `with_session_broadcast_cap` | `with_session_broadcast` | renamed |
| src/adapters/config/memory.rs:224 | `with_forward_broadcast_cap` | `with_forward_broadcast` | renamed |
| src/adapters/config/memory.rs:238 | `with_notify_force_flush` | `with_force_flush` | renamed |
| src/adapters/config/memory.rs:252 | `with_peer_gc_interval` | `with_gc_interval` | renamed |
| src/adapters/config/memory.rs:259 | `with_max_commands_per_session` | `with_command_limit` | renamed |
| src/adapters/config/memory.rs:266 | `with_max_shells_per_session` | `with_shell_limit` | renamed |
| src/adapters/config/memory.rs:273 | `with_max_transfers_per_session` | `with_transfer_limit` | renamed |
| src/adapters/config/memory.rs:323 | `shell_max_buffer_size` | `shell_buffer_cap` | renamed |
| src/adapters/config/memory.rs:327 | `command_max_buffer_size` | `command_buffer_cap` | renamed |
| src/adapters/config/memory.rs:335 | `output_max_bytes_cap` | `output_bytes_cap` | renamed |
| src/adapters/config/memory.rs:339 | `list_max_items_default` | `list_items_default` | renamed |
| src/adapters/config/memory.rs:343 | `list_max_items_cap` | `list_items_cap` | renamed |
| src/adapters/config/memory.rs:383 | `max_commands_per_session` | `command_limit` | renamed |
| src/adapters/config/memory.rs:387 | `max_shells_per_session` | `shell_limit` | renamed |
| src/adapters/config/memory.rs:391 | `max_transfers_per_session` | `transfer_limit` | renamed |
| src/adapters/lifecycle/cascade.rs:105 | `install_auto_disconnect_hook` | `install_disconnect_hook` | renamed |
| src/adapters/lifecycle/refcount.rs:268 | `grace_until_ms_atomic` | `grace_until_atomic` | renamed |
| src/adapters/lifecycle/refcount.rs:468 | `compensate_after_subscribe` | `compensate_subscribe` | renamed (previously unrecorded, review D) |
| src/adapters/notifier/rmcp_peer.rs:129 | `gc_closed_peers_with` | `sweep_peers_with` | renamed |
| src/adapters/notifier/rmcp_peer_handle.rs:64 | `peer_key_from_context` | `peer_key` | renamed |
| src/adapters/repo/dashmap/command.rs:138 | `count_running_by_session` | `count_running` | renamed |
| src/adapters/repo/dashmap/rsync.rs:145 | `count_active_by_session` | `count_active` | renamed |
| src/adapters/repo/dashmap/rsync.rs:60 | `count_active_in_bucket` | `count_active_bucket` | renamed |
| src/adapters/repo/dashmap/rsync.rs:97 | `insert_if_under_cap` | `insert_under_cap` | renamed |
| src/adapters/repo/dashmap/transfer.rs:120 | `insert_if_under_cap` | `insert_under_cap` | renamed |
| src/adapters/repo/dashmap/transfer.rs:201 | `count_running_by_session` | `count_running` | renamed |
| src/adapters/repo/dashmap/transfer.rs:76 | `count_running_in_bucket` | `count_running_bucket` | renamed |
| src/adapters/rsync/sftp/mod.rs:1215 | `send_skip_dry_run` | `send_skip` | renamed |
| src/adapters/rsync/sftp/probe.rs:144 | `probe_with_scratch_root` | `probe_scratch_root` | renamed |
| src/adapters/rsync/wire/blocks.rs:135 | `u32_as_strong_len_default` | `strong_len_default` | renamed |
| src/adapters/rsync/wire/blocks.rs:232 | `validate_prologue_invariants` | `validate_prologue` | renamed |
| src/adapters/rsync/wire/flist.rs:1008 | `skip_id_name_suffix` | `skip_name_suffix` | renamed |
| src/adapters/rsync/wire/flist.rs:1197 | `cast_i32_to_u32` | `u32_from_i32` | renamed |
| src/adapters/rsync/wire/flist.rs:1525 | `gen_flist_local_with_opts` | `gen_flist_preserve` | renamed |
| src/adapters/rsync/wire/flist.rs:1556 | `gen_flist_local_with_filters` | `gen_flist_filtered` | renamed |
| src/adapters/rsync/wire/flist.rs:344 | `path_to_posix_bytes` | `posix_path_bytes` | renamed |
| src/adapters/rsync/wire/flist.rs:589 | `leading_bit_for_varint` | `varint_leading_bit` | renamed |
| src/adapters/rsync/wire/flist.rs:726 | `drain_io_error_endlist` | `drain_io_endlist` | renamed |
| src/adapters/rsync/wire/flist.rs:763 | `is_io_error_endlist_marker` | `is_io_endlist` | renamed |
| src/adapters/rsync/wire/hash.rs:94 | `hash_fast_block_of_four` | `hash_four_block` | renamed |
| src/adapters/rsync/wire/match_.rs:203 | `emit_block_match_tokens` | `emit_match_tokens` | renamed |
| src/adapters/rsync/wire/match_.rs:265 | `emit_single_literal_tail` | `emit_literal_tail` | renamed |
| src/adapters/rsync/wire/match_.rs:497 | `slide_window_one_byte` | `slide_one_byte` | renamed |
| src/adapters/rsync/wire/mod.rs:378 | `walk_local_flist_for_push` | `walk_push_flist` | renamed |
| src/adapters/rsync/wire/mod.rs:436 | `drive_post_handshake_push` | `post_handshake_push` | renamed |
| src/adapters/rsync/wire/mod.rs:501 | `drive_post_handshake_pull` | `post_handshake_pull` | renamed |
| src/adapters/rsync/wire/mod.rs:579 | `send_filter_terminator_and_flist_ext` | `send_filter_flist` | renamed |
| src/adapters/rsync/wire/mod.rs:604 | `write_io_error_sentinel` | `write_io_sentinel` | renamed |
| src/adapters/rsync/wire/mod.rs:693 | `build_rsync_server_cmdline` | `server_cmdline` | renamed |
| src/adapters/rsync/wire/mod.rs:754 | `pull_path_with_trailing_slash` | `trailing_slash_path` | renamed |
| src/adapters/rsync/wire/mod.rs:777 | `run_handshake_via_msg` | `handshake_via_msg` | renamed |
| src/adapters/rsync/wire/mod.rs:825 | `parse_le_i32_at` | `parse_le_i32` | renamed |
| src/adapters/rsync/wire/mod.rs:840 | `drain_compat_flags_from_accum` | `drain_compat_flags` | renamed |
| src/adapters/rsync/wire/mod.rs:901 | `write_lver_through_channel` | `write_lver` | renamed |
| src/adapters/rsync/wire/mod.rs:919 | `compat_flags_extra_bytes` | `compat_extra_bytes` | renamed |
| src/adapters/rsync/wire/receiver.rs:1286 | `write_null_sum_blockset` | `write_null_sum` | renamed |
| src/adapters/rsync/wire/receiver.rs:249 | `drive_receiver_with_opts` | `drive_receiver_opts` | renamed |
| src/adapters/rsync/wire/receiver.rs:288 | `receive_flist_and_prepare` | `receive_prepare_flist` | renamed |
| src/adapters/rsync/wire/receiver.rs:347 | `sort_entries_for_request_index` | `sort_request_entries` | renamed |
| src/adapters/rsync/wire/receiver.rs:357 | `path_to_sort_bytes` | `sort_path_bytes` | renamed |
| src/adapters/rsync/wire/receiver.rs:371 | `read_io_error_sentinel` | `read_io_sentinel` | renamed |
| src/adapters/rsync/wire/receiver.rs:453 | `request_one_or_skip` | `request_or_skip` | renamed |
| src/adapters/rsync/wire/receiver.rs:650 | `apply_post_phase_attrs` | `apply_post_attrs` | renamed |
| src/adapters/rsync/wire/receiver.rs:820 | `remove_files_outside_set` | `remove_outside_files` | renamed |
| src/adapters/rsync/wire/receiver.rs:841 | `remove_dirs_outside_set` | `remove_outside_dirs` | renamed |
| src/adapters/rsync/wire/sender.rs:224 | `drive_send_files_loop` | `drive_send_files` | renamed |
| src/adapters/rsync/wire/sender.rs:386 | `process_dry_run_transfer` | `dry_run_transfer` | renamed |
| src/adapters/rsync/wire/session.rs:302 | `compat_flags_extra_bytes` | `compat_extra_bytes` | renamed |
| src/adapters/rsync/wire/tokens.rs:107 | `emit_whole_file_tokens` | `emit_whole_tokens` | renamed |
| src/adapters/serial/state.rs:449 | `read_history_from_cursor` | `read_history` | renamed |
| src/adapters/serial/state.rs:511 | `clear_peer_cursors_for` | `clear_peer_cursors` | renamed |
| src/adapters/sftp/internal/sftp.rs:1103 | `write_to_sftp_file` | `write_sftp_file` | renamed |
| src/adapters/sftp/internal/sftp.rs:1226 | `open_local_file_for_write` | `open_local_write` | renamed |
| src/adapters/sftp/internal/sftp.rs:376 | `remote_digest_or_err` | `remote_digest` | renamed |
| src/adapters/sftp/internal/sftp.rs:553 | `stat_local_for_resume` | `stat_local_resume` | renamed |
| src/adapters/sftp/internal/sftp.rs:568 | `stat_local_for_resume_optional` | `stat_local_optional` | renamed |
| src/adapters/sftp/internal/sftp.rs:581 | `stat_remote_for_resume` | `stat_remote_resume` | renamed |
| src/adapters/sftp/internal/sftp.rs:602 | `open_remote_size_required` | `require_remote_size` | renamed |
| src/adapters/sftp/internal/sftp.rs:935 | `open_remote_file_for_write` | `open_remote_write` | renamed |
| src/adapters/sftp/rsync_fs_impl.rs:309 | `remote_meta_to_attrs` | `meta_to_attrs` | renamed |
| src/adapters/sftp/russh_sftp_adapter.rs:311 | `count_inflight_for_session` | `count_inflight` | renamed (previously unrecorded, review D) |
| src/adapters/sftp/russh_sftp_adapter.rs:899 | `fresh_entity_with_plan` | `entity_with_plan` | renamed (previously unrecorded, review D) |
| src/adapters/ssh/fake.rs:367 | `queue_execute_async_ok` | `queue_exec_ok` | renamed |
| src/adapters/ssh/fake.rs:372 | `queue_execute_async_error` | `queue_exec_err` | renamed |
| src/adapters/ssh/fake.rs:383 | `queue_open_shell_ok` | `queue_open_ok` | renamed |
| src/adapters/ssh/fake.rs:391 | `queue_open_shell_error` | `queue_open_err` | renamed |
| src/adapters/ssh/fake.rs:396 | `queue_write_shell_ok` | `queue_write_ok` | renamed |
| src/adapters/ssh/fake.rs:401 | `queue_write_shell_error` | `queue_write_err` | renamed |
| src/adapters/ssh/fake.rs:406 | `queue_close_shell_ok` | `queue_close_ok` | renamed |
| src/adapters/ssh/fake.rs:411 | `queue_close_shell_error` | `queue_close_err` | renamed |
| src/adapters/ssh/fake.rs:428 | `wait_for_connect_entries` | `wait_connect_entries` | renamed |
| src/adapters/ssh/fake.rs:532 | `pop_execute_async_outcome` | `pop_exec_outcome` | renamed |
| src/adapters/ssh/fake.rs:545 | `pop_open_shell_outcome` | `pop_open_outcome` | renamed |
| src/adapters/ssh/fake.rs:562 | `pop_write_shell_outcome` | `pop_write_outcome` | renamed |
| src/adapters/ssh/fake.rs:575 | `pop_close_shell_outcome` | `pop_close_outcome` | renamed |
| src/adapters/ssh/fake.rs:592 | `mint_default_shell_id` | `mint_shell_id` | renamed |
| src/adapters/ssh/internal/client.rs:190 | `connect_to_ssh_with_retry` | `connect_with_retry` | renamed |
| src/adapters/ssh/internal/command.rs:105 | `open_channel_under_deadline` | `open_channel_deadline` | renamed |
| src/adapters/ssh/internal/command.rs:143 | `open_and_exec_command` | `open_exec_command` | renamed |
| src/adapters/ssh/internal/command.rs:166 | `open_session_with_retry` | `open_session_retry` | renamed |
| src/adapters/ssh/internal/command_async.rs:127 | `is_transient_open_error` | `is_transient_open` | renamed |
| src/adapters/ssh/internal/command_async.rs:183 | `run_with_cancellation_and_timeout` | `run_cancel_timeout` | renamed |
| src/adapters/ssh/internal/command_async.rs:332 | `execute_ssh_command_async_pty` | `exec_pty_async` | renamed |
| src/adapters/ssh/internal/command_async.rs:356 | `request_pty_on_channel` | `request_pty` | renamed |
| src/adapters/ssh/internal/command_async.rs:37 | `execute_ssh_command_async` | `exec_command_async` | renamed |
| src/adapters/ssh/russh_adapter.rs:1272 | `spawn_command_registration` | `spawn_command_register` | renamed |
| src/adapters/ssh/russh_adapter.rs:1282 | `spawn_async_with_pump` | `spawn_async_pump` | renamed |
| src/adapters/ssh/russh_adapter.rs:1444 | `spawn_shell_writer_task` | `spawn_shell_writer` | renamed |
| src/adapters/ssh/russh_adapter.rs:1524 | `spawn_shell_reader_task` | `spawn_shell_reader` | renamed |
| src/adapters/ssh/russh_adapter.rs:1673 | `build_async_command_info` | `build_command_info` | renamed |
| src/adapters/ssh/russh_adapter.rs:1747 | `drain_channel_until_close` | `drain_channel` | renamed |
| src/adapters/ssh/russh_adapter.rs:351 | `with_command_status_sink` | `with_command_status` | renamed |
| src/adapters/ssh/russh_adapter.rs:360 | `with_shell_status_sink` | `with_shell_status` | renamed |
| src/adapters/ssh/russh_adapter.rs:371 | `with_command_registration_sink` | `with_command_register` | renamed |
| src/adapters/ssh/russh_adapter.rs:380 | `with_shell_registration_sink` | `with_shell_register` | renamed |
| src/adapters/ssh/russh_adapter.rs:985 | `run_forward_accept_loop` | `forward_accept_loop` | renamed |
| src/adapters/subscription/lane_bridge.rs:171 | `with_inline_max_and_coalesce` | `with_inline_limits` | renamed |
| src/adapters/subscription/lane_bridge.rs:256 | `notify_lanes_with_bytes` | `notify_all_bytes` | renamed |
| src/adapters/subscription/lane_bridge.rs:269 | `notify_lanes_inline_bytes` | `notify_inline_bytes` | renamed |
| src/adapters/subscription/lane_bridge.rs:316 | `notify_one_lane_inline_only` | `notify_one_inline` | renamed |
| src/adapters/subscription/legacy.rs:104 | `legacy_kind_to_port` | `kind_to_port` | renamed |
| src/adapters/subscription/legacy.rs:549 | `record_bytes_with_tail` | `record_tail_bytes` | renamed |
| src/adapters/subscription/legacy.rs:559 | `maybe_flush_local_counter` | `maybe_flush_local` | renamed |
| src/adapters/subscription/legacy.rs:580 | `byte_triggered_flushes_total` | `byte_flush_total` | renamed |
| src/adapters/subscription/legacy.rs:795 | `broadcast_resource_updated` | `broadcast_updated` | renamed (previously unrecorded, review D) |
| src/adapters/subscription/legacy.rs:859 | `run_peer_gc_tick` | `peer_gc_tick` | renamed (previously unrecorded, review D) |
| src/adapters/subscription/memory_registry.rs:1172 | `collect_uris_for_peer` | `uris_for_peer` | renamed (previously unrecorded, review D) |
| src/adapters/subscription/memory_registry.rs:329 | `release_if_idle_uri` | `release_idle_uri` | renamed (previously unrecorded, review D) |
| src/adapters/subscription/memory_registry.rs:517 | `advance_sub_byte_cursor` | `advance_sub_cursor` | renamed (previously unrecorded, review D) |
| src/adapters/subscription/memory_registry.rs:711 | `subscribe_with_sub_id` | `subscribe_known_id` | renamed (previously unrecorded, review D) |
| src/adapters/subscription/subscriber_lane.rs:602 | `lanes_for_uri_public` | `lanes_for_uri` | renamed |
| src/adapters/subscription/subscriber_lane.rs:622 | `snapshot_lanes_for_uri` | `snapshot_uri_lanes` | renamed |
| src/adapters/subscription/subscriber_lane.rs:859 | `lane_dispatch_drop_newest` | `dispatch_drop_newest` | renamed |
| src/adapters/subscription/subscriber_lane.rs:880 | `lane_dispatch_drop_oldest` | `dispatch_drop_oldest` | renamed |
| src/adapters/subscription/subscriber_lane.rs:950 | `lane_dispatch_block_slow` | `dispatch_block_slow` | renamed |
| src/application/cancel_command.rs:220 | `drive_cancel_and_snapshot` | `cancel_and_snapshot` | renamed |
| src/application/cancel_command.rs:238 | `wait_for_status_transition` | `await_status_change` | renamed |
| src/application/connect_session.rs:364 | `collect_identity_candidates` | `identity_candidates` | renamed |
| src/application/connect_session.rs:458 | `rank_by_agent_affinity` | `rank_by_agent` | renamed |
| src/application/disconnect_agent.rs:190 | `close_lanes_for_resource` | `close_resource_lanes` | renamed |
| src/application/disconnect_session.rs:189 | `close_lanes_for_resource` | `close_resource_lanes` | renamed |
| src/application/get_command_output.rs:208 | `fetch_or_not_found` | `fetch_required` | renamed |
| src/application/list_resources.rs:225 | `collect_transfer_resources` | `residual` | restored for family consistency (review C); still flagged |
| src/application/read_resource.rs:392 | `with_max_read_bytes` | `with_read_cap` | renamed |
| src/application/upload_file.rs:316 | `guard_local_path_is_file` | `guard_local_file` | renamed |
| src/application/wait_for_pattern.rs:335 | `scan_for_first_match` | `find_first_match` | renamed |
| src/composition/prod.rs:232 | `build_use_cases_inner` | `residual` | restored for family consistency (review C); still flagged |
| src/composition/prod.rs:728 | `build_server_with_lifecycle` | `build_lifecycle_server` | renamed |
| src/composition/prod.rs:751 | `build_server_with_leak_watcher` | `build_leak_server` | renamed |
| src/domain/lifecycle.rs:141 | `release_with_default_grace` | `release_default_grace` | renamed (previously unrecorded, review D) |
| src/embed/dispatcher.rs:116 | `shell_open_args_for` | `open_args_for` | renamed |
| src/embed/dispatcher.rs:139 | `shell_write_args_for` | `write_args_for` | renamed |
| src/embed/dispatcher.rs:146 | `shell_key_args_for` | `key_args_for` | renamed |
| src/embed/event_mux.rs:357 | `build_inline_push_event` | `inline_push_event` | renamed |
| src/embed/event_mux.rs:389 | `parse_inline_push_params` | `parse_inline_params` | renamed |
| src/infra/mcp/args/connection.rs:185 | `ssh_connect_input_schema` | `connect_input_schema` | renamed |
| src/infra/mcp/args/connection.rs:85 | `default_retry_delay_ms` | `default_retry_delay` | renamed |
| src/infra/mcp/args/execute.rs:100 | `default_release_when_no_subs` | `default_release` | renamed |
| src/infra/mcp/args/execute.rs:108 | `default_lifecycle_grace_ms` | `default_grace_ms` | renamed |
| src/infra/mcp/args/execute.rs:115 | `default_run_max_output_bytes` | `default_run_output` | renamed |
| src/infra/mcp/args/execute.rs:122 | `default_disconnect_after_run` | `default_disconnect_after` | renamed |
| src/infra/mcp/args/execute.rs:129 | `default_stop_on_failure` | `default_stop_early` | renamed |
| src/infra/mcp/args/execute.rs:48 | `default_command_timeout_secs` | `default_command_timeout` | renamed |
| src/infra/mcp/args/execute.rs:69 | `default_wait_timeout_secs` | `default_wait_timeout` | renamed |
| src/infra/mcp/args/execute.rs:76 | `default_max_output_bytes` | `default_output_bytes` | renamed |
| src/infra/mcp/args/execute.rs:92 | `default_run_timeout_secs` | `default_run_timeout` | renamed |
| src/infra/mcp/args/rsync.rs:177 | `default_release_when_no_subs` | `default_release` | renamed |
| src/infra/mcp/args/serial.rs:80 | `default_read_timeout_ms` | `default_read_timeout` | renamed |
| src/infra/mcp/args/sftp.rs:20 | `default_wait_timeout_secs` | `default_wait_timeout` | renamed |
| src/infra/mcp/args/sftp.rs:28 | `default_release_when_no_subs` | `default_release` | renamed |
| src/infra/mcp/args/sftp.rs:36 | `default_lifecycle_grace_ms` | `default_grace_ms` | renamed |
| src/infra/mcp/args/shell.rs:101 | `default_pattern_timeout_secs` | `default_pattern_timeout` | renamed |
| src/infra/mcp/args/shell.rs:109 | `default_release_when_no_subs` | `default_release` | renamed |
| src/infra/mcp/args/shell.rs:117 | `default_lifecycle_grace_ms` | `default_grace_ms` | renamed |
| src/infra/mcp/args/shell.rs:45 | `default_max_buffer_size` | `default_buffer_cap` | renamed |
| src/infra/mcp/args/shell.rs:73 | `default_max_output_bytes` | `default_output_bytes` | renamed |
| src/infra/mcp/args/shell.rs:87 | `default_wait_timeout_secs` | `default_wait_timeout` | renamed |
| src/infra/mcp/error_detail.rs:115 | `detail_for_policy_max` | `residual` | restored for family consistency (review C); still flagged |
| src/infra/mcp/error_detail.rs:140 | `detail_for_policy_lag` | `residual` | restored for family consistency (review C); still flagged |
| src/infra/mcp/error_detail.rs:221 | `detail_for_truncated_source` | `residual` | restored for family consistency (review C); still flagged |
| src/infra/mcp/error_detail.rs:275 | `detail_for_inline_push` | `residual` | restored for family consistency (review C); still flagged |
| src/infra/mcp/helpers/output.rs:45 | `truncate_utf8_safe_tail` | `truncate_tail_utf8` | renamed |
| src/infra/mcp/helpers/output.rs:66 | `truncate_utf8_safe_head` | `truncate_head_utf8` | renamed |
| src/infra/mcp/helpers/output.rs:78 | `find_char_boundary_forward` | `char_boundary_forward` | renamed |
| src/infra/mcp/helpers/structured.rs:105 | `error_text_and_structured` | `error_text_structured` | renamed |
| src/infra/mcp/helpers/structured.rs:82 | `ok_text_and_structured` | `ok_text_structured` | renamed |
| src/infra/mcp/leak_warn_bridge.rs:95 | `spawn_bridge_with_receiver` | `spawn_with_receiver` | renamed |
| src/infra/mcp/prompts.rs:249 | `render_run_one_shot` | `render_one_shot` | renamed |
| src/infra/mcp/prompts.rs:259 | `render_investigate_session` | `render_investigate` | renamed |
| src/infra/mcp/prompts.rs:269 | `render_upload_and_verify` | `render_upload_verify` | renamed |
| src/infra/mcp/prompts.rs:281 | `render_interactive_shell_drive` | `render_shell_drive` | renamed |
| src/infra/mcp/prompts.rs:301 | `render_push_first_long_command` | `render_push_command` | renamed |
| src/infra/mcp/prompts.rs:313 | `render_push_first_interactive_shell` | `render_push_shell` | renamed |
| src/infra/mcp/prompts.rs:325 | `render_push_first_file_transfer` | `render_push_transfer` | renamed |
| src/infra/mcp/prompts.rs:338 | `render_subscription_hygiene_audit` | `render_hygiene_audit` | renamed |
| src/infra/mcp/render/connection.rs:124 | `next_hint_for_session` | `next_for_session` | renamed |
| src/infra/mcp/render/connection.rs:138 | `append_persistent_or_expiry` | `append_lifetime` | renamed |
| src/infra/mcp/render/connection.rs:229 | `next_hint_for_suggested` | `next_for_suggested` | renamed |
| src/infra/mcp/render/connection.rs:314 | `list_sessions_render_with_warnings` | `sessions_warned_render` | renamed |
| src/infra/mcp/render/connection.rs:351 | `append_sub_leak_risk_warnings` | `append_leak_warnings` | renamed |
| src/infra/mcp/render/connection.rs:412 | `next_hint_for_list_sessions` | `hint_list_sessions` | renamed |
| src/infra/mcp/render/connection.rs:437 | `append_anti_leak_hint` | `append_anti_leak` | renamed |
| src/infra/mcp/render/connection.rs:685 | `list_sessions_structured_with_warnings` | `sessions_warned_json` | renamed |
| src/infra/mcp/render/connection.rs:706 | `anti_leak_hint_text` | `anti_leak_text` | renamed |
| src/infra/mcp/render/connection.rs:724 | `next_for_list_sessions` | `next_list_sessions` | renamed |
| src/infra/mcp/render/connection.rs:739 | `disconnect_agent_structured` | `disconnect_agent` | renamed |
| src/infra/mcp/render/connection.rs:819 | `disconnect_many_structured` | `disconnect_many` | renamed |
| src/infra/mcp/render/execute.rs:111 | `build_get_command_output_head` | `build_output_head` | renamed |
| src/infra/mcp/render/execute.rs:136 | `next_hint_for_running_command` | `next_for_running` | renamed |
| src/infra/mcp/render/execute.rs:174 | `list_commands_render_with_warnings` | `commands_warned_render` | renamed |
| src/infra/mcp/render/execute.rs:206 | `append_next_for_running` | `append_next_running` | renamed |
| src/infra/mcp/render/execute.rs:346 | `get_command_output_structured` | `command_output_structured` | renamed |
| src/infra/mcp/render/execute.rs:398 | `list_commands_structured_with_warnings` | `commands_warned_json` | renamed |
| src/infra/mcp/render/execute.rs:514 | `next_hint_for_run_kept_alive` | `next_run_alive` | renamed |
| src/infra/mcp/render/execute.rs:659 | `next_hint_for_batch` | `next_for_batch` | renamed |
| src/infra/mcp/render/execute.rs:66 | `next_hint_for_execute` | `next_for_execute` | renamed |
| src/infra/mcp/render/execute.rs:681 | `append_batch_executed_block` | `append_batch_block` | renamed |
| src/infra/mcp/render/execute.rs:77 | `get_command_output_render` | `command_output_render` | renamed |
| src/infra/mcp/render/serial.rs:118 | `serial_send_key_render` | `residual` | restored for family consistency (review C); still flagged |
| src/infra/mcp/render/serial.rs:150 | `serial_list_ports_render` | `residual` | restored for family consistency (review C); still flagged |
| src/infra/mcp/render/serial.rs:169 | `serial_list_open_render` | `residual` | restored for family consistency (review C); still flagged |
| src/infra/mcp/render/serial.rs:196 | `open_entry_from_state` | `entry_from_state` | renamed |
| src/infra/mcp/render/sftp.rs:108 | `append_resumed_from_line` | `append_resumed_line` | renamed |
| src/infra/mcp/render/sftp.rs:168 | `next_hint_for_transfer` | `next_for_transfer` | renamed |
| src/infra/mcp/render/sftp.rs:241 | `next_hint_for_in_flight_transfer` | `next_in_flight` | renamed |
| src/infra/mcp/render/sftp.rs:348 | `transfer_progress_structured` | `transfer_progress` | renamed |
| src/infra/mcp/render/shell.rs:103 | `append_initial_buffer_line` | `append_initial_line` | renamed |
| src/infra/mcp/render/shell.rs:113 | `next_hint_for_shell_open` | `next_shell_open` | renamed |
| src/infra/mcp/render/shell.rs:142 | `shell_send_key_render` | `shell_press_render` | renamed |
| src/infra/mcp/render/shell.rs:180 | `next_hint_for_shell_drive` | `next_shell_drive` | renamed |
| src/infra/mcp/render/shell.rs:199 | `shell_drive_await_push_hint` | `await_push_hint` | renamed |
| src/infra/mcp/render/shell.rs:244 | `append_shell_read_subscribe_steering` | `append_subscribe_steering` | renamed |
| src/infra/mcp/render/shell.rs:264 | `shell_wait_for_render` | `wait_for_render` | renamed |
| src/infra/mcp/render/shell.rs:303 | `next_hint_for_wait_for` | `next_wait_for` | renamed |
| src/infra/mcp/render/shell.rs:347 | `shell_open_structured_with_initial` | `shell_initial_structured` | renamed |
| src/infra/mcp/render/shell.rs:396 | `shell_send_key_structured` | `shell_press_structured` | renamed |
| src/infra/mcp/render/shell.rs:44 | `shell_open_render_with_initial` | `shell_open_initial` | renamed |
| src/infra/mcp/render/shell.rs:446 | `wait_for_status_lower` | `wait_status_lower` | renamed |
| src/infra/mcp/render/shell.rs:457 | `shell_wait_for_structured` | `wait_for_structured` | renamed |
| src/infra/mcp/render/shell.rs:75 | `append_shell_open_header` | `append_open_header` | renamed |
| src/infra/mcp/render/subscription.rs:129 | `append_subscribe_inline_flags` | `append_subscribe_flags` | renamed |
| src/infra/mcp/render/subscription.rs:142 | `append_subscribe_advisories` | `append_subscribe_advice` | renamed |
| src/infra/mcp/render/subscription.rs:445 | `append_sub_stats_inline_lines` | `append_stats_inline` | renamed |
| src/infra/mcp/resource_handlers.rs:509 | `map_rsync_read_error` | `rsync_read_error` | renamed |
| src/infra/mcp/resource_handlers.rs:617 | `parse_rsync_progress_uri` | `parse_rsync_progress` | renamed |
| src/infra/mcp/tool_router.rs:1008 | `drive_with_command_progress` | `drive_command_progress` | renamed |
| src/infra/mcp/tool_router.rs:1063 | `drive_with_transfer_progress` | `drive_transfer_progress` | renamed |
| src/infra/mcp/tool_router.rs:1114 | `drive_with_wait_for_progress` | `drive_wait_progress` | renamed |
| src/infra/mcp/tool_router.rs:1222 | `resolve_initial_peek_ms` | `peek_budget_ms` | renamed |
| src/infra/mcp/tool_router.rs:1232 | `resolve_initial_peek_tick_ms` | `peek_tick_ms` | renamed |
| src/infra/mcp/tool_router.rs:1242 | `resolve_initial_buffer_max_bytes` | `peek_buffer_cap` | renamed |
| src/infra/mcp/tool_router.rs:1267 | `peek_initial_shell_buffer` | `peek_shell_buffer` | renamed |
| src/infra/mcp/tool_router.rs:199 | `render_tool_error_smart` | `render_error_smart` | renamed |
| src/infra/mcp/tool_router.rs:2078 | `ssh_shell_wait_for` | `residual` | wire: MCP tool name |
| src/infra/mcp/tool_router.rs:215 | `render_tool_error_with_suggestions` | `render_error_suggestions` | renamed |
| src/infra/mcp/tool_router.rs:3083 | `run_serial_send_key` | `run_send_key` | renamed |
| src/infra/mcp/tool_router.rs:3097 | `render_send_key_ok` | `send_key_ok` | renamed |
| src/infra/mcp/tool_router.rs:3128 | `key_label_to_bytes` | `key_label_bytes` | renamed |
| src/infra/mcp/tool_router.rs:3154 | `run_serial_list_ports` | `run_list_ports` | renamed |
| src/infra/mcp/tool_router.rs:3172 | `run_serial_list_open` | `run_list_open` | renamed |
| src/infra/mcp/tool_router.rs:334 | `collect_forward_suggestions` | `forward_suggestions` | renamed |
| src/infra/mcp/tool_router.rs:3387 | `clamp_run_output_bytes` | `clamp_run_output` | renamed |
| src/infra/mcp/tool_router.rs:3394 | `build_run_connect_request` | `run_connect_request` | renamed |
| src/infra/mcp/tool_router.rs:343 | `collect_forward_suggestions` | `forward_suggestions` | renamed |
| src/infra/mcp/tool_router.rs:3433 | `session_id_from_connect` | `connect_session_id` | renamed |
| src/infra/mcp/tool_router.rs:3448 | `spawn_and_wait_for_command` | `spawn_and_wait` | renamed |
| src/infra/mcp/tool_router.rs:3864 | `build_batch_structured_entries` | `batch_entries` | renamed |
| src/infra/mcp/tool_router.rs:3915 | `render_tool_error_body` | `render_error_body` | renamed |
| src/infra/mcp/tool_router.rs:3923 | `validate_disconnect_many_args` | `validate_disconnect_many` | renamed |
| src/infra/mcp/tool_router.rs:4034 | `supported_protocol_versions` | `protocol_versions` | renamed |
| src/infra/mcp/tool_router.rs:4066 | `build_experimental_capabilities` | `experimental_caps` | renamed |
| src/infra/mcp/tool_router.rs:4098 | `record_inline_push_capability` | `record_inline_cap` | renamed |
| src/infra/mcp/tool_router.rs:4113 | `record_inline_push_for_peer` | `record_inline_peer` | renamed |
| src/infra/mcp/tool_router.rs:4234 | `supported_protocol_versions` | `residual` | external rmcp trait method |
| src/infra/mcp/tool_router.rs:705 | `rsync_transport_arg_to_selection` | `selection_from_arg` | renamed |
| src/infra/mcp/tool_router.rs:714 | `run_ssh_rsync_cancel` | `run_rsync_cancel` | renamed |
| src/infra/mcp/tool_router.rs:741 | `run_ssh_rsync_stats` | `run_rsync_stats` | renamed |
| src/infra/mcp/tool_router.rs:987 | `spawn_leak_warn_bridge_if_wired` | `spawn_leak_bridge` | renamed |
| src/ports/command_repo.rs:55 | `count_running_by_session` | `count_running` | renamed |
| src/ports/config.rs:102 | `max_rsync_per_session` | `rsync_limit` | renamed |
| src/ports/config.rs:44 | `shell_max_buffer_size` | `shell_buffer_cap` | renamed |
| src/ports/config.rs:47 | `command_max_buffer_size` | `command_buffer_cap` | renamed |
| src/ports/config.rs:53 | `output_max_bytes_cap` | `output_bytes_cap` | renamed |
| src/ports/config.rs:56 | `list_max_items_default` | `list_items_default` | renamed |
| src/ports/config.rs:59 | `list_max_items_cap` | `list_items_cap` | renamed |
| src/ports/config.rs:89 | `max_commands_per_session` | `command_limit` | renamed |
| src/ports/config.rs:92 | `max_shells_per_session` | `shell_limit` | renamed |
| src/ports/config.rs:95 | `max_transfers_per_session` | `transfer_limit` | renamed |
| src/ports/notifier.rs:119 | `forward_record_bytes_with_tail` | `forward_tail_bytes` | renamed |
| src/ports/notifier.rs:134 | `forward_compensate_truncation` | `forward_truncation` | renamed |
| src/ports/notifier.rs:149 | `forward_gc_closed_lanes` | `forward_lane_gc` | renamed |
| src/ports/rsync_repo.rs:48 | `insert_if_under_cap` | `insert_under_cap` | renamed |
| src/ports/rsync_repo.rs:86 | `count_active_by_session` | `count_active` | renamed |
| src/ports/subscriber_registry.rs:120 | `record_bytes_with_tail` | `record_tail_bytes` | renamed |
| src/ports/subscriber_registry.rs:157 | `advance_peer_byte_cursor` | `advance_peer_cursor` | renamed |
| src/ports/subscriber_registry.rs:163 | `gc_closed_peers` | `sweep_peers` | renamed (previously unrecorded, review E) |
| src/adapters/subscription/legacy.rs:324 | `gc_closed_peers` | `sweep_peers` | renamed (previously unrecorded, review E) |
| src/ports/transfer_repo.rs:42 | `insert_if_under_cap` | `insert_under_cap` | renamed |
| src/ports/transfer_repo.rs:89 | `count_running_by_session` | `count_running` | renamed |

rows=359 residual=11
