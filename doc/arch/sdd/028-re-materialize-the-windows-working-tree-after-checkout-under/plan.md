# Implementation Plan: Re-Materialize The Windows Working Tree After Checkout

## Overview

One Windows-only CI step after checkout: `git rm -r -q --cached .` then
`git reset -q --hard HEAD`, so the working tree is rewritten under the
current `.gitattributes`. The index must equal HEAD afterwards. No test
changes.

## Technical Approach

In the Windows Build & test job, after `actions/checkout`:

```yaml
- name: Re-materialize the working tree under .gitattributes
  if: runner.os == 'Windows'
  shell: bash
  run: |
    git rm -r -q --cached .
    git reset -q --hard HEAD
    git status --porcelain
```

`git status --porcelain` must print nothing. A clean workspace re-materializes
to the same bytes; a stale CRLF file is rewritten.

## Proof

Linux gates green and unchanged; full `speckit verify`; catalogue unchanged;
two `speckit validate --offline` runs. The next CI run proves the Windows
integration path and the Python step.

## File Map

| File | Requirement |
| --- | --- |
| `.github/workflows/ci.yml` | FR-001 |
| `doc/arch/sdd/028-.../`, the feature file | FR-002 |

## Constitution

P-06 (gate), P-09 (en-US), D-07 (exact config).

## Rollback

Remove the step; the previous behavior returns.

## Evidence

- Step "Re-materialize working tree (LF)" sits right after checkout in `build-test`, Windows-only; fails when `git status --porcelain` is non-empty.
- Quality and Release are unaffected (no byte-exact reads; reasons recorded in the workflow).
- YAML parses; a local simulation from a stale CRLF worktree turns 3,747/3,274 CR bytes in `memory_registry.rs`/`Cargo.lock` into 0, the test needles match, and the failure branch exits 1.
- `make gates` green; validate green. The next CI run proves the real runner.

## Open Decisions

None; the step is measured.
