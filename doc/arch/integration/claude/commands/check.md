---
description: "Compile every target with the test-fixtures feature"
allowed-tools: Bash(make check)
disable-model-invocation: true
---
Run `make check` from the repository root (dev profile only).

Use it after touching the application layer or its deterministic test adapters.

Report the result in one line: pass, or the first failing step with its
shortest decisive error line and `path:line`. Do not fix anything unless asked.
