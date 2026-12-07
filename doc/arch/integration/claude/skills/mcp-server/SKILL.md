---
name: mcp-server
description: How ssh-mcp exposes MCP - the tool router and its feature-gated forward router, the idempotency wrapper, argument and output-schema types, tool description sections, the block-markdown envelope and error rendering, resources and templates, the three transports and binaries, protocol negotiation, and the tool catalogue - with the end-to-end add-a-tool list and the file to copy for each. Use when adding or changing a tool, argument, resource, notification or transport.
---
# The MCP server surface

Rules: `.claude/rules/mcp-wire-contract.md` (P-04, P-05, D-11). The wire is
frozen; additions are opt-in and keep today's output by default.

## Router and feature gating

`#[tool_router]` sits on the generic
`impl McpSshServer<UseCases<...18 generics>>` in
`src/infra/mcp/tool_router.rs`. `ssh_forward` lives in its own
`#[tool_router(router = forward_router)]` block merged by
`combined_tool_router`, because the macro emits routes unconditionally and a
`#[cfg]` tool cannot sit in the base block.

Every `#[tool(title, annotations(read_only_hint/destructive_hint/idempotent_hint),
description, output_schema = schema_for_type::<XResult>())]` body is wrapped in
`with_idempotency(..., fingerprint_args(&args), ...)` keyed by
`_meta.idempotency_key`; errors are not cached.

## Arguments and schemas

Args structs live in `src/infra/mcp/args/*.rs` and derive
`Deserialize, Serialize, JsonSchema`. Doc comments become field descriptions;
defaults use `#[schemars(default = "fn")]`. Modules are exposed with `pub mod`,
never `pub use`. Output-schema structs live in `src/infra/mcp/results.rs`.

## Description sections

Sections actually used: `When to use:`, `Workflow:`, `Overlap guidance:`,
`Status values:`, `Errors:`, `Cost:` (37-39 tools) and `Idempotency:` (12).
`NEXT:` and `HINT:` are response-body lines (`src/infra/mcp/render/mod.rs`); the
hygiene tail is the response-body helper `append_hygiene`
(`src/infra/mcp/render/subscription.rs`), and structured output also carries a
`"next"` array. `REVIEW_CHECKLIST.md` still prescribes an older
`When: / Push: / Cleanup: / Cost: / Idempotency: / Hygiene:` footer that the
code does not use.

## Rendering and errors

Text starts `TOOL: STATUS`, one `KEY: value` per line; output blocks are
`--- name [8-hex nonce] ---`, tail-truncated on UTF-8 boundaries
(`src/infra/mcp/helpers/output.rs`, `helpers/nonce.rs`). Exact-string tests
guard it (`render_output_block_with_content`,
`src/infra/mcp/render/connection.rs::tests::disconnect_render_emits_block`).
`ok_text_and_structured`/`error_text_and_structured` add `structured_content`
unless `SSH_MCP_STRUCTURED_CONTENT` disables it (`helpers/structured.rs`).

Errors are three lines, uppercase tool name in text (`SSH_UPLOAD: ERROR`),
lowercase in structured; DETAIL is capped at 2048 bytes; fix text comes from
`error_detail::detail_for` (`src/infra/mcp/helpers/error.rs`). `classify_error`
feeds `render_tool_error` / `render_tool_error_smart` (closest-match ids on
NOT_FOUND). Resource handlers return `invalid_params`, `resource_not_found` or
`internal_error` (`src/infra/mcp/resource_handlers.rs`).

## Resources

`list_resources` adds live `rsync://` URIs; `read_resource` handles `rsync://`
first; subscribe/unsubscribe resolve the peer through `PeerTable`.
`resources/templates/list` advertises 5 templates (6 with `port_forward`), in
RFC 6570 form-style `{?cursor}`; `rsync://` is not a template
(`src/infra/mcp/resource_templates.rs`). Schemes: shell://, command://,
transfer://, session://, forward://, serial://, rsync://. `RmcpNotifier` sends
`notifications/resources/updated` (`src/adapters/notifier/rmcp_adapter.rs`).

ADR 0012 inline push adds `notifications/ssh/output`
`{sub_id, uri, seq, cursor_after, bytes_b64, len, truncated}` (base64 RFC 4648
standard alphabet); it needs `sub_open inline_push=true` plus a client that
echoes `experimental.ssh_inline_push`, else the response carries
`HINT: RECOMMENDED: ...falling back to pull-mode`.

## Transports and binaries

- `ssh-mcp-stdio` builds a multi-thread runtime and calls `server.serve(stdio())`
  (`src/bin/ssh_mcp_stdio.rs`, `run_stdio` in `src/composition/prod.rs`; starts
  the leak watcher and peer GC).
- `ssh-mcp` is HTTP: axum + rmcp `StreamableHttpService`,
  `LocalSessionManager`, `legacy_session_mode=true`, the SDK default loopback
  `Host` allow-list, binds `MCP_HOST` (default 0.0.0.0), `MCP_PORT` (8000) and
  `MCP_HTTP_PATH` (/); one server per HTTP session via the factory; peer GC but
  no leak watcher; no auth (TM-001). axum 0.8 rejects `nest_service("/")`; use
  `fallback_service`.
- `ssh-mcp-tail`: subcommands `daemon`, `run`, `shell` (`src/embed/cli.rs`);
  NDJSON ops `#[serde(tag="op")]` (13 ops, `src/embed/parser.rs`); in-process
  rmcp client over `tokio::io::duplex(64 KiB)` (`AsyncRwTransport`,
  `src/embed/duplex_transport.rs`); its client advertises `ssh_inline_push`;
  NDJSON protocol tag `ssh-mcp-ndjson/1` (`src/embed/formatter.rs`); no peer GC
  or leak watcher.

## Protocol

Version ceiling `V_2025_11_25`; a known revision gets itself back, an
unknown/newer one gets the ceiling (`tool_router.rs` initialize). Capabilities:
tools (listChanged), resources (subscribe, listChanged), prompts, experimental
`ssh_inline_push {version:1}`. `server/discover` without initialize returns
`-32022` (`tests/v7_protocol_negotiation.rs`). 10 static prompts
(`src/infra/mcp/prompts.rs`).

## Catalogue

`scripts/export_tool_catalog.py` runs stdio `tools/list`, sorts, and freezes
name/title/description/annotations/params/$defs/outputSchemaBytes plus the
server version into `docs/TOOL_CATALOG.md` and `docs/tool-catalog.json`
(39 tools with `port_forward`, 38 without). `make tools-export-check` exits 1 on
drift; a version bump alone is drift. `make tools-export` only when the owner
asks.

## Add a tool end to end

Traced from `ssh_upload`:

1. Domain types and error (`src/domain/transfer.rs`, `src/domain/error.rs`).
2. Port (`src/ports/sftp_client.rs`).
3. Use case (`src/application/upload_file.rs`).
4. Adapter and fake (`src/adapters/sftp/russh_sftp_adapter.rs`, `fake.rs`).
5. `UseCases` field (`src/composition/mod.rs`) and build in `prod.rs`.
6. Args (`src/infra/mcp/args/sftp.rs`).
7. Output-schema struct (`src/infra/mcp/results.rs`).
8. Text and structured render (`src/infra/mcp/render/sftp.rs`).
9. `#[tool]` fn in `tool_router.rs`, errors via `render_tool_error_smart`,
   feature-gated tools in a separate router.
10. New error code: `classify_error` tags, `error_detail.rs`, the
    `docs/LLM_GUIDE.md` handbook, ADR 0007 category.
11. Upstream `NEXT:`/`HINT:` lines and the tool count in `INSTRUCTIONS_*` in
    `tool_router.rs`.
12. `docs/API.md` (plus RESOURCES/MIGRATION if relevant).
13. `make dev && make tools-export-check`.
14. Tests: unit, smoke suites `tests/v4_smoke.rs`..`v7_*`, `scripts/test_*.py`.

New args default to today's output (for example `RESUMED_FROM` is omitted when
0, `render/sftp.rs`).

## Known pitfalls and drift

- `SshUploadResult` has no `resumed_from` field, but structured output emits it.
- Infra calls `adapters::serial::state` directly, against the layer table.
- `INVALID_LIFETIME`/`INVALID_LAG_POLICY` are never emitted and the frozen tool
  descriptions name codes the server does not emit (`sub_open`, `sub_filter`,
  `sub_pause`/`sub_resume` descriptions).

## Templates

| Need | Copy |
|---|---|
| Base tool router | `src/infra/mcp/tool_router.rs` |
| Feature-gated tool router | `ssh_forward` block in `src/infra/mcp/tool_router.rs` |
| Args struct | `src/infra/mcp/args/sftp.rs` |
| Output-schema struct | `src/infra/mcp/results.rs` |
| Text and structured render | `src/infra/mcp/render/sftp.rs` |
| Envelope and nonce | `src/infra/mcp/helpers/output.rs`, `helpers/nonce.rs` |
| Error rendering | `src/infra/mcp/helpers/error.rs`, `error_detail.rs` |
| Resource handler | `src/infra/mcp/resource_handlers.rs` |
| Resource template | `src/infra/mcp/resource_templates.rs` |
| Idempotency wrapper | `src/infra/mcp/idempotency.rs` |
