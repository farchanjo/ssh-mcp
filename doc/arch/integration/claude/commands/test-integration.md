---
description: "Run the integration, chaos and smoke suites with nextest and test-fixtures"
allowed-tools: Bash(make test-integration)
disable-model-invocation: true
---
Run `make test-integration` from the repository root (dev profile only).

Snapshot suites here guard the frozen MCP wire envelope; a snapshot diff is a wire change, not a test to update.

Report the result in one line: pass, or the first failing step with its
shortest decisive error line and `path:line`. Do not fix anything unless asked.
