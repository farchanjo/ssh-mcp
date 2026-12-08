---
id: 01a25743-c75d-7789-ad9c-ac56795c58ab
number: 030
slug: extend-the-windows-python-skip-to-every-test-that-drives-a
status: implemented
created_at: 2026-12-08T20:06:29.469867735Z
---
# Feature Specification: Extend The Windows Python Skip To Every Local-SSHD Shell Test

Feature: 030-extend-the-windows-python-skip-to-every-test-that-drives-a
Created: 2026-12-08

CI run 48144933956 is green except
`test_v47_llm_workflows.py::test_w15_initial_buffer_emits_banner`, which
fails `local_sshd: cannot spawn /bin/sh: [WinError 2]` (fast, thanks to 029).
It needs the POSIX shell but the 029 hook missed it: it reaches `local_sshd`
through a fixture other than `ssh_target`/`local_sshd`. The Linux simulation
could not reveal it because `/bin/sh` exists there.

The fix covers every test that drives a local_sshd shell, by fixture closure
or an explicit marker. Ops-lead chooses the more robust form and lists the 25
remaining Windows-selected tests with why each is neutral.

No ADR: scripts and CI doc only.

## Why

- The Windows subset must contain only neutral tests.
- A missed fixture edge fails CI.
- A marker or closure makes the boundary explicit.

## Behavior after the feature

1. The Windows skip covers every local_sshd shell user; on Windows 25 pass,
   94 skip, 0 fail.
2. Linux/macOS still run 119.
3. Ops-lead lists the 25 selected tests and why each is neutral.

## Invariants

- **I-1** Only `scripts/**`, `pytest.ini`/`conftest.py` and `CI.md` change.
- **I-2** Linux/macOS collection and results are unchanged.
- **I-3** The skip reason stays explicit.

## User Stories

- As a maintainer, I want the Windows subset to contain only neutral tests.
- As a reviewer, I want the selected 25 justified.

## Out of Scope

- Making `/bin/sh` exist on Windows.
- Rust changes.

## Functional Requirements

### FR-001 Cover every local_sshd shell test

Extend the hook by fixture closure or an explicit `posix_shell` marker; apply
it to `test_w15` and any sibling.

**Acceptance.**
Windows reports 25 passed / 94 skipped / 0 failed.

### FR-002 Justify the subset

List the 25 Windows-selected tests and why each is neutral.

**Acceptance.**
The list is in the plan; no selected test spawns a shell.

### FR-003 Prove Linux and the gate

Linux/macOS collect 119 with the same results; `make gates` green; full
`speckit verify`.

**Acceptance.**
Every command green; no Rust diff.

## Security Requirements

The program baseline applies (`doc/arch/quality/verification-baseline.md`);
scripts only.

## Acceptance Scenarios

Given the Windows hook
When  pytest collects
Then  every local_sshd shell test skips and 25 neutral tests run (FR-001).

Given the selected set
When  it is reviewed
Then  each test is justified neutral (FR-002).

Given Linux
When  the suite runs
Then  it collects 119 with the same results (FR-003).

## Edge Cases

- A test that spawns a shell indirectly is covered by the marker/closure.
- `SSH_MCP_TEST_TARGET` set still runs the full suite.
- A neutral test that merely reads a file stays selected.

## Observability

No metric, span or log line changes.

## Clarifications

Answered on 2026-12-08.

### Q-1 Why no ADR?

Scripts and CI doc only; no port or wire surface.
