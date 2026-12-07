# Language server first

Every read, navigation, review, refactor and verification of source code goes through the 
language server of the file's language, through the LSP tool. This holds in the main 
context and in every subagent, without exception, for exploration and for answering 
questions, not only for edits.

The language-server plugins are enabled at project scope and never at user or global scope: 
the committed `doc/arch/integration/claude/settings.json` declares them together with 
the project-local `speckit-local` directory marketplace under 
`doc/arch/integration/claude/marketplaces/`, and 
`speckit integration install claude --settings` installs that fragment; 
`speckit lsp sync` regenerates this file from the committed `[lsp]` table.

<!-- speckit:lsp:begin -->
| Language | Plugin | Server |
|---|---|---|
| rust | rust-analyzer-lsp | rust-analyzer |
| python | pyright-lsp | pyright-langserver |
| cue | cue-lsp | cue |
<!-- speckit:lsp:end -->

Use the operation that matches the need:

- `documentSymbol` before reading a file whole.
- `workspaceSymbol`, always with a query, for a symbol known by name and not by place.
- `goToDefinition` for where a symbol is defined.
- `findReferences` before a rename, removal or signature change, and before declaring a symbol
  unused.
- `hover` for a type, a signature or a doc comment.
- `goToImplementation` for the implementers of a trait.
- `prepareCallHierarchy`, then `incomingCalls` and `outgoingCalls`, for callers and callees.

A review of a diff follows the symbols the diff touches the same way.

`grep`, `rg`, `find`-and-read and reading a file whole are never a substitute for a symbol 
question in a covered language. Text search is allowed only for text that is not a symbol 
(a log line, an error message, a comment, a configuration key, documentation, generated 
files), for file names and globs, for a language with no server (shell, Gherkin, Markdown, 
TOML, templates, Rego), and as the first step when `workspaceSymbol` did not answer, after 
which the work continues with the server.

When the server does not answer, say so; never fall back in silence. An empty answer right 
after the first call is asked again once and confirmed with a text search before stating 
that a symbol is unused. "No LSP server available for file type" means the plugin is not 
loaded: ask for a reload, then verify the project-scope enablement (`enabledPlugins` in 
`doc/arch/integration/claude/settings.json`, installed with `speckit 
integration install claude --settings`); never install the server globally. A failed or 
timed-out server is named in the report with its reason.

In a git worktree the server indexes the checkout the session was opened in: only 
`documentSymbol` answers for a worktree path, so ask about the same path in the indexed 
checkout and confirm anything the branch changed with the compiler.

`hover` on a dependency symbol is allowed; `goToDefinition` into a dependency to read its 
implementation is forbidden.

Every brief for code work names the LSP tool for the step that writes and for the step 
that verifies, and never tells a subagent to navigate code with `grep` when a server 
covers the language. Every report says which LSP operations were used or why the server 
could not answer.
