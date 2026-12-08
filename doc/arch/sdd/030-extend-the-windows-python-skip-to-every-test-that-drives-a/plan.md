# Implementation Plan: Extend The Windows Python Skip To Every Local-SSHD Shell Test

## Overview

Extend the 029 hook to `test_w15_initial_buffer_emits_banner` and any sibling
that reaches `local_sshd` through another fixture. Ops-lead chooses fixture
closure or an explicit marker and justifies the 25 selected neutral tests.
No ADR.

## Technical Approach

1. Identify every test that drives a `local_sshd` shell, including the
   indirect fixture route of `test_w15`. The fixture-closure form already
   covers every fixture user; the three files that build `LocalSshdFixture`
   by hand (`test_v47_llm_workflows.py::test_w15_initial_buffer_emits_banner`,
   all of `test_v47_initial_buffer.py`, and the twelve `local_fx` tests of
   `test_v5_adversarial.py`) carry the explicit `posix_shell` marker.
2. Register the marker in `pytest_configure` (the guard denies `pytest.ini`
   to this feature scope); the Windows hook skips it with the stated reason.
3. List the 25 Windows-selected tests in `plan.md` with why each is neutral.
4. Linux/macOS unchanged: 119 collected, same results.

## Proof

Windows simulation 25 passed / 94 skipped / 0 failed; Linux 119/119;
`make gates`; full `speckit verify`; catalogue unchanged; two validate runs;
no Rust diff. The next CI run proves the real Windows runner.

## File Map

| File | Requirement |
| --- | --- |
| `scripts/conftest.py` (hook + marker registration) | FR-001 |
| `scripts/test_v47_llm_workflows.py`, `scripts/test_v47_initial_buffer.py`, `scripts/test_v5_adversarial.py` | FR-001 |
| `CI.md` | FR-002 |
| `doc/arch/sdd/030-.../`, the feature file | FR-002, FR-003 |

## Constitution

P-06 (gate), P-09 (en-US), D-07 (exact config).

## Rollback

Revert the hook/marker change; the `test_w15` failure returns.

## Open Decisions

Ops-lead chooses closure or marker; the choice is recorded in the task tick.
Chosen: fixture closure for every fixture user plus the `posix_shell` marker
for the direct `LocalSshdFixture(...)` constructions the closure cannot see.

## Windows-selected tests

The 25 items the Windows hook leaves selected, each neutral because it only
drives the local ssh-mcp binary over MCP (handshake, catalogue, prompts,
schema/error paths) and never opens an SSH exec or shell channel:

| Test | Why neutral |
| --- | --- |
| `test_http.py::test_initialize_handshake` | MCP `initialize` only |
| `test_http.py::test_tools_list_returns_v7_catalogue` | `tools/list` only |
| `test_http.py::test_resources_list_initially_empty` | `resources/list` on an empty server |
| `test_http.py::test_invalid_session_id_returns_error` | `ssh_exec` with a bogus session id |
| `test_stdio.py::test_stdio_initialize_returns_server_info` | MCP `initialize` only |
| `test_stdio.py::test_stdio_tools_list_returns_v7_catalogue` | `tools/list` only |
| `test_stdio.py::test_stdio_invalid_session_id_returns_error` | `ssh_exec` with a bogus session id |
| `test_v47_batches.py::test_batch_unknown_session_rejected` | `ssh_exec_batch` with a bogus session id |
| `test_v47_batches.py::test_disconnect_many_empty_list_rejected` | `ssh_disconnect_many` with an empty list |
| `test_v47_batches.py::test_disconnect_many_too_many_rejected` | `ssh_disconnect_many` with 65 fake ids |
| `test_v47_prompts.py::test_prompts_list_returns_five_entries` | `prompts/list` only |
| `test_v47_prompts.py::test_each_prompt_carries_title_description_and_arguments` | `prompts/list` metadata only |
| `test_v47_prompts.py::test_run_one_shot_command_renders_with_args` | `prompts/get` rendering only |
| `test_v47_prompts.py::test_investigate_session_renders_with_args` | `prompts/get` rendering only |
| `test_v47_prompts.py::test_upload_and_verify_renders_with_args` | `prompts/get` rendering only |
| `test_v47_prompts.py::test_interactive_shell_drive_renders_with_args` | `prompts/get` rendering only |
| `test_v47_prompts.py::test_cleanup_agent_renders_with_args` | `prompts/get` rendering only |
| `test_v47_prompts.py::test_prompts_get_unknown_name_returns_error` | `prompts/get` unknown name |
| `test_v47_prompts.py::test_prompts_get_missing_required_argument_returns_error` | `prompts/get` missing argument |
| `test_v47_prompts.py::test_prompts_get_each_prompt_with_valid_args` | `prompts/get` rendering only |
| `test_v47_prompts.py::test_prompts_list_is_stable` | repeated `prompts/list` only |
| `test_v7_rsync_http.py::test_rsync_initial_lists_three_new_tools` | `tools/list` schema only |
| `test_v7_rsync_http.py::test_rsync_no_session_returns_session_not_found` | `ssh_rsync` with a bogus session id |
| `test_v7_rsync_stdio.py::test_rsync_stdio_lists_three_new_tools` | `tools/list` only |
| `test_v7_rsync_stdio.py::test_rsync_stdio_no_session_returns_session_not_found` | `ssh_rsync` with a bogus session id |

The two `local_sshd`-independent rsync tests are the only rsync items selected:
every other rsync case opens a session first.
