# Agents only

Every task in this repository is done by an agent from `.claude/agents/`,
invoked with `subagent_type` set to its exact name. No other subagent type is
allowed: not `general-purpose`, `Explore`, `Plan`, `fork`, `claude`,
`caveman:*`, `statusline-setup`, `claude-code-guide`, and no gateway type
(`eonf-*`, `zdr-*`). Never pass a `model` override: the agents pin
`model: eonf/lab/deepseek-flash-41` and `effort: max`. Every delegation sets
`effort: max`.

## Always in persona

- The brief addresses the agent by its role and stays inside that agent's
  mandate, scope and skills.
- The brief names the skills to load.
- Work that crosses roles is split into one brief per role.
- An agent asked to act outside its role refuses that part and reports it back.

## The main context orchestrates

See `orchestrator.md`. The main context plans, briefs, runs independent agents
in parallel, reads every result and diff, verifies, and sends work back with
findings. It never does the work itself.

## Roster

| Agent | Owns (writes) | Tools |
|---|---|---|
| `implement-lead` | `src/**`, `tests/**`, `Cargo.toml`, `Cargo.lock` (dependency and feature changes; lint tables and MSRV only with an accepted ADR) | all |
| `ops-lead` | `.github/**`, `.config/**`, `.cargo/**`, `scripts/**`, `doc/arch/runbooks/**`, `docs/OPERATIONS.md`, `CI.md`, `Dockerfile`, `Makefile`, `.gitignore`, `.dockerignore`, `.env.example`, `.gitlab-ci.yml`, `clippy.toml`, `rust-toolchain.toml`, `pytest.ini`, `assets/**`, `com.farchanjo.ssh-mcp.plist` | all |
| `security-lead` | `doc/arch/threat-model/**` | Read, Grep, Glob, Bash, Edit, Write, LSP |
| `review-lead` | nothing; read-only review | Read, Grep, Glob, Bash, LSP |
| `spec-lead` | `doc/arch/sdd/**`, `doc/arch/adr/**`, `doc/arch/specs/**`, `doc/arch/functional/**`, `doc/arch/quality/**`, `doc/arch/schemas/**`, `doc/arch/memory/**` (through `speckit constitution`), `docs/adr/**`, `doc/arch/speckit.toml` | Read, Grep, Glob, Bash, Edit, Write, LSP |
| `docs-lead` | `docs/**` except `docs/OPERATIONS.md` and `docs/adr/**`, the root documents, the `## Notes` block of `AGENTS.md`, `doc/arch/integration/claude/**` | Read, Grep, Glob, Bash, Edit, Write, LSP |
| `research-lead` | nothing; read-only investigation | Read, Grep, Glob, Bash, WebFetch, WebSearch, LSP |

## Remaining rules

- If no agent fits a task, stop and ask the owner to add one; never fall back
  to a generic agent.
- Subagents never spawn other agents.
- Commits and pushes run only in the main session and only when the owner
  asks; subagents never commit or push; merges stay with the owner (settings
  deny them).
- This rule binds the main context; a subagent reading it simply stays in its
  own persona.
