---
id: 01a25716-f4ee-768d-a082-94a30f6b7b8e
number: 029
slug: run-only-the-platform-neutral-python-mcp-subset-on-windows
status: implemented
created_at: 2026-12-08T19:17:32.014103495Z
---
# Feature Specification: Run Only The Platform-Neutral Python MCP Subset On Windows

Feature: 029-run-only-the-platform-neutral-python-mcp-subset-on-windows
Created: 2026-12-08

On Windows, the Python step of Windows Build & test fails 19 tests and times
out (CI run 48133522064, job 147715763327, master `d503d90`; the Rust side is
green). `scripts/helpers/local_sshd.py` runs remote commands with
`subprocess.Popen(cmd, shell=True, executable="/bin/sh")` (`:325-334`) and
imports Unix-only `pty` (`:381-415`); on Windows `/bin/sh` resolves to
`C:\bin\sh`. No ssh-mcp bug was found. A Popen failure kills the channel
thread without closing the channel (`:567-582`), so each failure costs a 60 s
timeout.

The docstrings at `scripts/test_http.py:5-6` and
`scripts/helpers/fixtures.py:8-11` wrongly claim the tests skip when
`SSH_MCP_TEST_TARGET` is unset.

The fix runs only the platform-neutral subset on Windows, fails a spawn fast,
and corrects the docs. No ADR: scripts and CI doc only.

## Why

- Most MCP tests are platform-neutral; only the sshd-backed ones are not.
- A spawn failure must close the channel, not hang for a minute.
- The docstring is the first thing a Windows contributor reads.

## Behavior after the feature

1. `scripts/conftest.py` gains a `pytest_collection_modifyitems` hook: on
   `sys.platform == "win32"` with no `SSH_MCP_TEST_TARGET`, items whose
   fixtures include `ssh_target` or `local_sshd` are skipped with a stated
   reason. 26 run, 93 skip.
2. The exec/shell spawn in `local_sshd.py` sends an error to the channel,
   exit status 127, and closes it on a spawn failure (fails in milliseconds).
3. The two docstrings state the real skip rule.
4. `CI.md` documents the Windows subset.
5. Linux and macOS run the full suite unchanged (119 collected, same
   results).

## Invariants

- **I-1** Only `scripts/**` and `CI.md` change; no Rust.
- **I-2** Linux/macOS collection and results are unchanged.
- **I-3** The Windows skip reason is explicit; no silent skip.
- **I-4** A spawn failure cannot hang the channel.

## User Stories

- As a Windows contributor, I want the neutral tests to run and the sshd ones
  to skip with a reason.
- As a reviewer, I want a spawn failure to close fast.

## Out of Scope

- Making `local_sshd` work on Windows.
- Rust changes.

## Functional Requirements

### FR-001 Windows collection hook

Add the hook with the stated reason; 26 run, 93 skip on Windows.

**Acceptance.**
A Windows run reports 26 passed / 93 skipped.

### FR-002 Fast spawn failure

Catch the Popen failure, send the error, exit 127, close the channel.

**Acceptance.**
A failure path returns in milliseconds, not 60 s.

### FR-003 Docs

Correct both docstrings and document the subset in `CI.md`.

**Acceptance.**
The docstrings match the hook; CI.md names the subset.

### FR-004 Prove Linux and macOS

Linux/macOS collect 119 and report the same results; `make gates` green.

**Acceptance.**
Every command green; no Rust diff.

## Security Requirements

The program baseline applies (`doc/arch/quality/verification-baseline.md`);
scripts only.

## Acceptance Scenarios

Given a Windows runner without `SSH_MCP_TEST_TARGET`
When  pytest collects
Then  the sshd-backed items skip with the reason and 26 run (FR-001).

Given a failed spawn
When  the channel thread handles it
Then  the error and 127 are sent and the channel closes (FR-002).

Given Linux
When  the suite runs
Then  it collects 119 and reports the same results (FR-004).

## Edge Cases

- `SSH_MCP_TEST_TARGET` set on Windows keeps the sshd tests.
- A spawn failure during exec and during shell both close.
- A skip reason is one line.

## Observability

No metric, span or log line changes.

## Clarifications

Answered on 2026-12-08.

### Q-1 Why no ADR?

Scripts and CI doc only; no port or wire surface.
