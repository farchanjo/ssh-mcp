---
description: "Check the committed tool catalogue against the dev binary"
allowed-tools: Bash(make dev), Bash(make tools-export-check)
disable-model-invocation: true
---
Run `make dev`, then `make tools-export-check` from the repository root.

The check compares `docs/TOOL_CATALOG.md` and `docs/tool-catalog.json` with a
live `tools/list` from `target/debug`. Exit 1 means the catalogue drifted: name
the drifted tools, and regenerate with `make tools-export` only when the user
asks.
