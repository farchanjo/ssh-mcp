---
name: speckit
description: >-
  Project pointer for the speckit Spec-Driven Development loop used by ssh-mcp.
  Use before touching the corpus, a feature artifact or a guarded path; the
  operating procedure lives in the installed plugin skill and in ssh-mcp-dev.
---

# speckit in ssh-mcp

`doc/arch` is the source of truth; code follows the spec, never the other way
around. The guard runs in `enforce` mode.

- The operating skill is the installed `speckit:speckit` plugin skill: loop,
  phase commands, guard, verify and the exit codes 0-8.
- Project procedures and the stack skills are in
  [.claude/skills/ssh-mcp-dev/SKILL.md](../../../.claude/skills/ssh-mcp-dev/SKILL.md).
- The always-loaded rules are [.claude/rules/speckit-workflow.md](../../../.claude/rules/speckit-workflow.md)
  and [.claude/rules/working-agreement.md](../../../.claude/rules/working-agreement.md).

## Loop

1. `speckit status`, then `speckit next`; run exactly the phase it names.
2. A feature runs `specify` -> `clarify` -> `plan` -> `tasks` -> `analyze` ->
   `implement` before any production code is written.
3. `speckit guard check <path>` before a write; exit 4 denies, and
   `--allow-out-of-spec` is never passed.
4. `speckit validate` is green before every commit; fix the artifact, never the
   rule.

The binary `--help` and `speckit manual` win over this pointer on drift.
