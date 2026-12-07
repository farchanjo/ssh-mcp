---
name: "lsp"
description: "Use the language server for cue, python, rust symbols: the  operation per need, the project-scope policy and the fallback path."
user-invocable:  false
paths:
  - "**/*.rs"
  - "**/*.py"
  - "**/*.cue"
---

# LSP

`doc/arch/integration/claude/rules/lsp.md` is the always-loaded policy; this skill is 
its operating procedure. The servers come from the project-scope plugins the committed 
settings enable and are reached through the LSP tool: in the main context and in every 
subagent, without exception, for exploration and for answering questions, not only for 
edits. Regenerate this file with `speckit lsp sync`.

## Load when

- A symbol must be found, read, renamed, removed or checked. 
- A signature or type is uncertain. 
- A review follows a diff through symbols. 
- A server does not answer and the fallback must be stated.

## Canonical sources

- `doc/arch/integration/claude/rules/lsp.md` — the policy. 
- `doc/arch/integration/claude/settings.json` — the project-scope `enabledPlugins` and 
the `speckit-local` marketplace entry; installed with `speckit integration 
install claude --settings`. 
- `AGENTS.md` — the language table and the worktree limit. 
- Reference: `references/operations.md`.

## Servers

The plugins are enabled at project scope and never at user or global scope.

<!-- speckit:lsp:begin -->
| Language | Plugin | Server |
|---|---|---|
| rust | rust-analyzer-lsp | rust-analyzer |
| python | pyright-lsp | pyright-langserver |
| cue | cue-lsp | cue |
<!-- speckit:lsp:end -->

## Procedure

1. Pick the operation for the need from `references/operations.md`. 
2. Before a rename, removal or signature change, run `findReferences`. 
3. An empty first answer is asked again once and confirmed with a text search before a 
symbol is called unused. 
4. `hover` on a dependency symbol is allowed; `goToDefinition` into a dependency to read 
its implementation is forbidden. 
5. A worktree path answers only `documentSymbol`; ask about the same path in the indexed 
checkout and confirm branch changes with the compiler. 
6. "No LSP server available for file type" means the plugin is not loaded: reload, then 
verify the project-scope enablement; never install globally.

## Quality bar

- `grep`, `rg`, `find`-and-read and reading a file whole never answer a symbol question 
in a covered language; text search stays for prose, log lines, error messages, comments, 
configuration keys, file names, globs, a language with no server (shell, Gherkin, 
Markdown, TOML, templates, Rego), and as the first step after an empty 
`workspaceSymbol`, after which the work continues with the server. 
- No silent fallback: a failed or timed-out server is named with its reason. 
- Every brief for code work names the LSP tool for the step that writes and for the step 
that verifies, and never tells a subagent to navigate code with `grep` when a server 
covers the language; every report says which LSP operations were used or why the server 
could not answer.
