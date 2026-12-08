# Implementation Plan: Keep LF Line Endings In Every Checkout

## Overview

One root `.gitattributes` with `* text=auto eol=lf`, plus `binary` for any
binary asset or fixture. No test changes. Ops-lead owns the file; the guard
scope gains `.gitattributes`.

## Technical Approach

1. Create `.gitattributes`:
   - `* text=auto eol=lf`
   - `assets/** binary` and any binary under the test fixtures, after ops-lead
     checks the tree for binaries.
2. Verify `git ls-files --eol` shows no CRLF in the index and no content
   change on Linux.
3. The next CI run proves the Windows integration path and the Python step.

## Proof

`make gates` on Linux (green, unchanged); full `speckit verify`;
`make tools-export-check` unchanged; two `speckit validate --offline` runs;
`git diff --stat` shows only `.gitattributes` plus the guard line.

## File Map

| File | Requirement |
| --- | --- |
| `.gitattributes` (new) | FR-001 |
| `doc/arch/speckit.toml` | FR-001 (guard scope) |
| `doc/arch/sdd/027-.../`, the feature file | FR-002 |

## Constitution

P-06 (gate), P-09 (en-US), D-07 (exact config).

## Rollback

Delete `.gitattributes`; the previous checkout behavior returns.

## Evidence

- `.gitattributes` carries `* text=auto eol=lf` plus defensive `binary` globs.
- No binary and no CRLF-native script is tracked today; `git ls-files --eol` reports 861 `i/lf w/lf`, 0 `i/crlf`; no tracked file renormalizes.
- CI sets no `core.autocrlf`; the runner's global config did the conversion.
- Linux gates 2,469 / 2,732 green; catalogue unchanged; verify 212/212.
- Only the next CI run proves the Windows integration tests and the Python step.

## Open Decisions

Ops-lead confirms the binary set before the file lands.
