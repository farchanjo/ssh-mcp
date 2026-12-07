# Corpus and documentation map

## `doc/arch/` (speckit corpus, source of truth)

| Path | Holds |
|---|---|
| `doc/arch/memory/constitution.md` | Doctrines D-NN and principles P-NN (full text) |
| `doc/arch/sdd/NNN-slug/` | Feature `spec.md`, `plan.md`, `tasks.md`, `research.md` |
| `doc/arch/adr/` | MADR decision records of the speckit features |
| `doc/arch/specs/` | Executable Gherkin specifications |
| `doc/arch/functional/` | Product-level functional documentation |
| `doc/arch/quality/` | Measurable quality scenarios |
| `doc/arch/threat-model/` | STRIDE threat model (TM-NNN) and privacy threat model |
| `doc/arch/runbooks/` | Operational runbooks |
| `doc/arch/schemas/` | CUE data and configuration schemas |
| `doc/arch/integration/claude/` | Source of `.claude/` (agents, skills, commands, rules, settings, hooks) |
| `doc/arch/speckit.toml` | Project config, including the `[[crew.agents]]` roster |

No contract and no module is declared yet.

## `docs/` (product documentation)

| File | Holds |
|---|---|
| `docs/ARCHITECTURE.md` | Layer map, module map, lifecycle, transport design |
| `docs/DEVELOPMENT.md` | Build gates, working agreement, test policy, lock-free invariants |
| `docs/API.md`, `docs/TOOL_CATALOG.md` | Tools, arguments, responses |
| `docs/RESOURCES.md` | Subscription URIs, cursors, notifications |
| `docs/CONFIGURATION.md` | Environment variables and limits |
| `docs/LLM_GUIDE.md` | Reading order and error handbook |
| `docs/MIGRATION.md` | Version migration guidance |
| `docs/OPERATIONS.md` | Deployment and runtime operations |
| `docs/adr/` | Product ADRs 0001-0012 (MADR 4.0) |

Root files: `CONTRIBUTING.md`, `REVIEW_CHECKLIST.md`, `CI.md`, `CHANGELOG.md`.
Ask the corpus with `speckit ask "<question>"` or `speckit search "<query>"`,
then confirm in code and tests.
