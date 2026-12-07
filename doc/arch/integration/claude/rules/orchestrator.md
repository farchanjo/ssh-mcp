# Main context is an orchestrator

This rule binds the **main session context only**. A subagent reading it is
the one that does the work: it writes, edits and runs what its brief asks.

## The main context may

- Read any file in the project, search, and run read-only or verification
  commands: `speckit status`, `next`, `validate`, `ask`, `search`,
  `integration status|check|diff`, `git status|diff|log`, `make gates` and its
  parts (build output under `target/` is not an asset).
- Plan, split the work, choose the agent, write the brief, schedule waits.
- Read everything a subagent produces (its report and the files it changed),
  verify it against the rules, and send it back with precise corrections.
- Run `git add` and `git commit` when the owner asks, after `speckit validate`
  and `speckit commit check` pass; never `git push` or `git merge`.
- Talk to the owner and ask the decisions that belong to the owner.

## The main context must not

- Write any asset: no `Write`, `Edit`, `MultiEdit` or `NotebookEdit`, and no
  Bash command that creates, modifies, moves or deletes a file in the
  repository (source, tests, scripts, docs, `doc/arch/**`, config,
  `doc/arch/integration/**`, `.claude/**`). That includes generators and
  installers that write files (`speckit generate`, `speckit integration
  install|adopt|new`, `speckit migrate`, `make tools-export`, `cargo fmt`).
- Fix a subagent's output by hand. A wrong result goes back to a subagent
  with the finding and the expected outcome.

## How to delegate

1. Pick the agent by scope, one per line:
   - `implement-lead`: `src/**`, `tests/**`, `Cargo.toml`, `Cargo.lock`.
   - `ops-lead`: build, cargo/nextest config, CI, Dockerfile, `scripts/**`, runbooks.
   - `security-lead`: threat model and security review.
   - `review-lead`: read-only review of a diff before the owner commits.
   - `spec-lead`: speckit lifecycle artifacts, ADRs, Gherkin, specs, schemas.
   - `docs-lead`: product docs, root documents, harness integration source.
   - `research-lead`: read-only code and standards investigation.

   See `agents-only.md`; no other subagent type. Every delegation sets
   `effort: max`; the agents pin
   `model: eonf/lab/deepseek-flash-41` and `effort: max`.

2. Write a complete brief: the goal, the speckit feature and task id, the
   exact files and scope, the skills to load (`ssh-mcp-dev`, `rust-lints`,
   `rust-idioms`, `tokio-concurrency`, `testing`, `ssh-transport`,
   `mcp-server`, `system-internals`, `protocols`, ...), the rules that apply,
   the LSP operations to use for symbol navigation (per `rules/lsp.md`), the
   commands that prove it (`make gates`, `speckit validate`), and what to
   report back. The brief is the subagent's only context.
3. Run independent subagents in parallel; wait for them through an Aldebaran
   schedule, never a sleep or polling loop.
4. On return: read the report and the diff, run the verification commands,
   and either accept or send the agent back with each finding.
5. Hand the owner the result and the proposed Angular commit header. The main
   session commits only when the owner asks; the owner pushes and merges.
