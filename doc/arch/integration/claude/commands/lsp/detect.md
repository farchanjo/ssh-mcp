---
description: "Name every detected language and classify it configured, ignored or unconfigured"
argument-hint: "[--json]"
allowed-tools: "Bash(speckit lsp detect:*)"
disable-model-invocation: true
---

# Explicit command contract

Run exactly one command from the repository root, only because the user invoked this command:

```bash
speckit lsp detect $ARGUMENTS
```

Offline and deterministic; `lsp sync` writes only under `doc/arch/integration/<harness>/` through the guard, and `--dry-run` writes nothing.
