# Implementation Plan: Run Only The Platform-Neutral Python MCP Subset On Windows

## Overview

Four small changes: a Windows-only collection hook, a fast spawn failure in
`local_sshd`, two docstrings, and the CI.md note. Linux/macOS unchanged.
No ADR.

## Technical Approach

1. `scripts/conftest.py`: `pytest_collection_modifyitems` checks
   `sys.platform == "win32"` and no `SSH_MCP_TEST_TARGET`; items whose
   fixtures include `ssh_target` or `local_sshd` get a `pytest.mark.skip`
   with the stated reason. 26 run, 93 skip.
2. `scripts/helpers/local_sshd.py:325-334` and `:381-415`: wrap the Popen;
   on failure send the error to the channel, exit status 127, close it (the
   `:567-582` path must not hang for 60 s).
3. `scripts/test_http.py:5-6` and `scripts/helpers/fixtures.py:8-11`: state
   the real skip rule.
4. `CI.md`: document the Windows subset.

## Proof

Linux/macOS collect 119 and report the same results; `make gates` green;
full `speckit verify`; catalogue unchanged; two `speckit validate --offline`
runs; no Rust diff. The next CI run proves the Windows 26/93.

## File Map

| File | Requirement |
| --- | --- |
| `scripts/conftest.py`, `scripts/helpers/local_sshd.py` | FR-001, FR-002 |
| `scripts/test_http.py`, `scripts/helpers/fixtures.py` | FR-003 |
| `CI.md` | FR-003 |
| `doc/arch/sdd/029-.../`, the feature file | FR-004 |

## Constitution

P-06 (gate), P-09 (en-US), D-07 (exact config).

## Rollback

Revert the four files; the previous Windows failure returns.

## Evidence

- `conftest.py` Windows skip hook; `_fail_channel` closes the channel with exit 127 on a spawn failure; both docstrings fixed; `CI.md` "Windows subset" section.
- Linux 119 collected, 119 passed; Windows simulation 26 passed / 93 skipped with the reason; 119 run when `SSH_MCP_TEST_TARGET` is set; spawn failure 0.55 s vs 10.59 s; make gates 2,732 green; validate ok.
- `CI.md` added to `specScopeGlobs`; the guard needs it.
- Only the next CI run proves the real Windows runner.

## Open Decisions

None.
