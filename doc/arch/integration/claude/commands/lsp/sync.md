---
description: "Write the committed language policy into the harness source"
argument-hint: "[--json]"
allowed-tools: "Bash(speckit lsp sync:*)"
disable-model-invocation: true
---

# Explicit command contract

Run exactly one command from the repository root, only because the user invoked this command:

```bash
speckit lsp sync $ARGUMENTS
```

Offline and deterministic; `lsp sync` writes only under `doc/arch/integration/<harness>/` through the guard, and `--dry-run` writes nothing.
