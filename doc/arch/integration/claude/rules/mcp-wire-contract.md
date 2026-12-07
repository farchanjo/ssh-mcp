---
paths:
  - "src/infra/**"
  - "src/domain/error.rs"
  - "src/adapters/config/**"
  - "tests/**"
  - "scripts/test_*.py"
  - "docs/API.md"
  - "docs/RESOURCES.md"
  - "docs/TOOL_CATALOG.md"
  - "docs/tool-catalog.json"
---
# MCP wire contract

- **P-04 The MCP wire is a frozen contract (block).** The published surface
  stays byte-identical for every existing consumer: tool names, the
  block-markdown envelope (`TOOL_NAME: STATUS` first line, one `KEY: value`
  per line, `_ID` suffixes, `--- name [nonce] ---` output headers with an
  8-hex-char nonce), the `structured_content` twin, resource URIs,
  environment-variable defaults and the error taxonomy. Errors are three
  lines: `TOOL_NAME: ERROR`, `REASON: [CODE] description`, `DETAIL: <one sentence>`.
  A new error code joins one of the seven categories of
  `docs/adr/0007-error-taxonomy.md` (`AUTH`, `TRANSPORT`, `REMOTE`, `RESOURCE`,
  `POLICY`, `STATE`, `INTERNAL`) with declared retry semantics before it is
  emitted. The exact-string render tests
  `src/infra/mcp/helpers/output.rs::tests::render_output_block_with_content` and
  `src/infra/mcp/render/connection.rs::tests::disconnect_render_emits_block`
  stay green.
- **P-05 Wire additions are additive and opt-in (block).** The wire grows by
  addition only: a new tool, a new argument that defaults to the current
  behaviour, or a capability advertised at `initialize` and echoed by the
  client. No existing tool argument, response line, default or notification
  method is edited in place.
- **D-11 Stable contracts (block).** Add a field instead of renaming one.

## What moves together

| Change | Also update |
|---|---|
| New tool, argument or response field | `docs/API.md`, then `make tools-export` |
| New tool | description sections `When to use:`, `Workflow:`, `Overlap guidance:`, `Status values:`, `Errors:`, `Cost:` (plus `Idempotency:` for mutating tools) and the upstream `NEXT:`/`HINT:` response lines in `src/infra/mcp/render/`; `REVIEW_CHECKLIST.md` still names an older footer |
| New push scheme or cursor change | `docs/RESOURCES.md` |
| New environment variable | `docs/CONFIGURATION.md` and the floor/cap in `src/adapters/config/internal/mod.rs` |
| New error code | `src/domain/error.rs`, `docs/LLM_GUIDE.md` error handbook, ADR 0007 |
| Wire-visible change | `docs/MIGRATION.md` and the Python suites in `scripts/test_*.py` |

Snapshot suites `tests/v4_smoke.rs`, `tests/v5_smoke.rs`,
`tests/v6_resume_smoke.rs` and `tests/v7_rsync_smoke.rs` must stay green; a
snapshot diff is a wire change, not a test to update.
