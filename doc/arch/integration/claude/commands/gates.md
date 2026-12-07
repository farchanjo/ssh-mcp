---
description: "Run the dev definition of done: fmt, dev clippy, lib and integration nextest suites"
allowed-tools: Bash(make gates)
disable-model-invocation: true
---
Run `make gates` from the repository root (dev profile only).

This is fmt, lint-dev, test and test-integration in order. It never builds release.

Report the result in one line: pass, or the first failing step with its
shortest decisive error line and `path:line`. Do not fix anything unless asked.
