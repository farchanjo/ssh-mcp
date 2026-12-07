---
description: "Run clippy with -D warnings under the dev profile"
allowed-tools: Bash(make lint-dev)
disable-model-invocation: true
---
Run `make lint-dev` from the repository root (dev profile only).

Never run `make lint` (release profile); CI owns it. Fix code, never add an `#[allow]` without a `reason`.

Report the result in one line: pass, or the first failing step with its
shortest decisive error line and `path:line`. Do not fix anything unless asked.
