# LSP operations

Every operation below goes through the LSP tool of the file's language.

| Need | Operation |
|---|---|
| What a file holds | `documentSymbol` before reading it whole |
| A symbol known by name, not place | `workspaceSymbol` with a query |
| Where a symbol is defined | `goToDefinition` |
| Every use of a symbol | `findReferences` |
| A type, signature or doc comment | `hover` |
| The implementers of a trait | `goToImplementation` |
| Callers and callees | `prepareCallHierarchy`, then `incomingCalls` / `outgoingCalls` |

## Rules

- `findReferences` runs before a rename, removal or signature change and before declaring
a symbol unused; an empty first answer is asked again once and confirmed with a text
search.
- A review of a diff follows the symbols the diff touches the same way.
- Text search stays for prose, log lines, error messages, comments, configuration keys,
file names and globs, a language with no server, and as the first step after an empty
`workspaceSymbol`.
- `hover` on a dependency is allowed; `goToDefinition` into a dependency is forbidden.
