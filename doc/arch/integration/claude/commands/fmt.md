---
description: "Check formatting with cargo fmt --check"
allowed-tools: Bash(make fmt)
disable-model-invocation: true
---
Run `make fmt` from the repository root (dev profile only).

To fix formatting, run `cargo fmt --all` only when the user asks for it.

Report the result in one line: pass, or the first failing step with its
shortest decisive error line and `path:line`. Do not fix anything unless asked.
