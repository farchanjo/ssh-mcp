---
description: "Report a missing binary, a user-scope plugin leak and settings drift"
argument-hint: "[--json]"
allowed-tools: "Bash(speckit lsp doctor:*)"
disable-model-invocation: true
---

# Explicit command contract

Run exactly one command from the repository root, only because the user invoked this command:

```bash
speckit lsp doctor $ARGUMENTS
```

Offline and deterministic; `lsp sync` writes only under `doc/arch/integration/<harness>/` through the guard, and `--dry-run` writes nothing.
