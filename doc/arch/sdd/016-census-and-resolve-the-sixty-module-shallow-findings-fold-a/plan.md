# Implementation Plan: Census And Resolve The Sixty Module Shallow Findings

## Overview

Sixty `module.shallow` findings, a census, and a per-module decision. Folding
is for a private single-caller module; widening is for a real caller; the
rest is a residual with a reason. Visibility-only widening is not used.
Moves follow ADR 0014; the program is ADR 0015; no ADR is needed for this
slice.

## Census

`speckit validate --offline --full` emits, for each site:

```
info <file> module.shallow [D-12]: module is long but exposes little <file>:L1
```

Measured: 21 modules carry a decision; 39 are residual by group. The count
is 60 before the edits; 55 remain (16 residuals above, 39 group residuals).

**Folded (6), one caller each:**

| Module | Caller |
| --- | --- |
| `adapters/auth/agent` | `adapters/auth/chain` |
| `adapters/ssh/internal/auth/agent` | `adapters/ssh/internal/auth/chain` |
| `adapters/lifecycle/grace_timer` | `adapters/lifecycle/refcount` (spawn/run narrowed private) |
| `adapters/subscription/filter` | `adapters/subscription/subscriber_lane` |
| `adapters/notifier/rmcp_adapter` | `adapters/notifier/rmcp_peer` |
| `adapters/rsync/sftp/executor` | `adapters/rsync/sftp/mod` |

**Residual (16), reason:**

| Module | Reason |
| --- | --- |
| `adapters/config/env` | one `ConfigPort` impl |
| `adapters/connect_flight/mod` | folding would trip `special-general-mix` (measured) |
| `adapters/lifecycle/leak_watcher` | 4 callers |
| `adapters/sftp/internal/sftp` | 5 callers |
| `adapters/rsync/sftp/mod.rs:1` | module root hosts the transport and the folded executor |
| `adapters/sftp/rsync_fs_impl` | port impl |
| `adapters/sftp/russh_sftp_adapter` | 4 callers |
| `adapters/ssh/internal/client` | fold would make `russh_adapter` 3,119 lines |
| `adapters/ssh/internal/command` | 012 split measured sound; merged still flags |
| `adapters/ssh/internal/command_async` | same |
| `adapters/ssh/russh_adapter` | port adapter |
| `adapters/subscription/channel_mux` | own port and fairness |
| `adapters/subscription/lane_bridge` | many callers |
| `adapters/subscription/legacy` | many callers |
| `adapters/subscription/memory_registry` | many callers |
| `adapters/subscription/subscriber_lane` | fold would make 3,291 lines |

Group residuals (39): `ports/` 8 (trait surface), `rsync/wire/` 8 (codec: `blocks`, `flist`, `match_`, `mod`, `ndx`, `receiver`, `sender`, `tokens`),
`repo/dashmap/` 6 (one impl per entity), `application/` 4 (`execute`),
`infra/mcp/` 5 (router), `embed/` 5 (binary), `composition/` 3 (root).

## Decision rules

- **Fold** when the module has one caller, no external caller, and the fold
  adds no `one-type-per-file` finding. The tests move with their names.
- **Widen** when more than one real caller needs one item; expose only that
  item.
- **Residual** otherwise, with the reason.
- A fold that would create a `one-type-per-file` finding is recorded and F-06
  owns it.

## Gate

`make check`, `make fmt`, `make lint-dev`, `make gates`,
`make dev && make tools-export-check` (no diff), full `speckit verify`
(0 failed, 0 unbound), two `speckit validate --offline` runs.
`speckit missing --offline --limit 500` shows no new corpus item. Report
every moved or renamed test.

## File Map

| File | Requirement |
| --- | --- |
| the censused modules | FR-001 to FR-004 |
| `doc/arch/sdd/016-.../`, the feature file | FR-005 |

## Constitution

P-01 (layer), P-04 (wire), P-06 (gate), P-09 (en-US), D-05 (deepen),
D-12 (one slice), ADR 0014 (moves), ADR 0015 (program, no suppression).

## Rollback

Revert the commits; each fold restores one module and its caller.

## Open Decisions

The census settles each module; the owner accepts the residual set.
