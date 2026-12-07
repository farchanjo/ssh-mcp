# Harness integration: claude

Native material for the `claude-code` harness. This directory is the only committed copy; the
installed files are derived and stay out of git.

Run `speckit integration install claude` to synchronize it, or `speckit integration diff claude`
to see every write first. `speckit integration adopt claude <destination>` copies an edit made
in the installed tree back here.

## Kinds

| Source | Installed at |
|---|---|
| `agents/` | `.claude/agents/` |
| `skills/` | `.claude/skills/` |
| `commands/` | `.claude/commands/` |
| `rules/` | `.claude/rules/` |
| `settings.json` | `.claude/settings.json` |
| `mcp.json` | `.mcp.json` |
