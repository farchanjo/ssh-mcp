# Implementation Plan: Make `ssh_sessions` Cheap Under Many Sessions

## Overview

Two additive args in `SshSessionsArgs`: `summary` default false and `probe`
default true. Summary renders counts only; probe=false skips the health loop.
Default bytes unchanged. ADR 0022 decides the exact shape and is presented to
the owner before code.

## Technical Approach

1. Args (`src/infra/mcp/args/connection.rs`): add both optional booleans with
   their `schemars(default)` helpers.
2. Use case (`src/application/list_sessions.rs`): when `probe` is false, skip
   the per-session loop and carry health as unknown; when `summary` is true,
   return the pre-cap total and an empty entry list.
3. Render (`src/infra/mcp/render/connection.rs`): the ADR-decided summary text
   (`SSH_SESSIONS: OK`, `TOTAL: <n>`, `NEXT:`) and the unknown-health entry form;
   the default path is untouched.
4. Result (`src/infra/mcp/ssh_sessions_result.rs`): `sessions: []`,
   `count: 0`, `total`, and a `summary` flag serialized only when true.
5. Catalogue (`make tools-export`), `docs/API.md`, `docs/MIGRATION.md`, a
   Python test.

## Proof

Default snapshot suites byte-identical; summary < 500 B at N=100; probe=false
latency flat in N; `make gates`; full `speckit verify`; validate twice.

## File Map

| File | Requirement |
| --- | --- |
| `src/infra/mcp/args/connection.rs`, `src/application/list_sessions.rs`, `src/infra/mcp/render/connection.rs`, `src/infra/mcp/ssh_sessions_result.rs` | FR-001, FR-002 |
| `docs/API.md`, `docs/MIGRATION.md`, `docs/tool-catalog.json`, `scripts/test_*.py` | FR-003 |
| `doc/arch/adr/0022-...md`, `doc/arch/sdd/031-.../`, the feature file | FR-004 |

## Constitution

P-04 (frozen), P-05 (opt-in), D-11 (add), P-06 (gate), P-09 (en-US),
ADR 0022.

## Rollback

Remove the two args and the summary/probe branches; the default path remains.

## Open Decisions

The three ADR decision points must be settled by the owner before code:
summary `count` semantics, `HEALTHY: unknown` render, and whether a per-agent
breakdown is worth adding.
