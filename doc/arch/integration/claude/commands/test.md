---
description: "Run the lib test suite with nextest"
allowed-tools: Bash(make test), Bash(cargo nextest run:*)
argument-hint: "[nextest filter]"
disable-model-invocation: true
---
Run `make test` from the repository root (dev profile only).

Pass a filter as `cargo nextest run --lib <filter>` when $ARGUMENTS names one.

Report the result in one line: pass, or the first failing step with its
shortest decisive error line and `path:line`. Do not fix anything unless asked.
