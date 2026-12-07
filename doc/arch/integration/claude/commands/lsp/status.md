---
description: "Show each effective language with its server, origin, harness state and scope"
argument-hint: "[--json]"
allowed-tools: "Bash(speckit lsp status:*)"
disable-model-invocation: true
---

# Explicit command contract

Run exactly one command from the repository root, only because the user invoked this command:

```bash
speckit lsp status $ARGUMENTS
```

Offline and deterministic; `lsp sync` writes only under `doc/arch/integration/<harness>/` through the guard, and `--dry-run` writes nothing.
