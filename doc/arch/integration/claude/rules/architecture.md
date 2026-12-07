---
paths:
  - "src/**"
  - "tests/**"
  - "Cargo.toml"
---
# Architecture (hexagonal, six layers)

- **P-01 Inward dependencies and static dispatch (block).** An import points
  inward through `domain` -> `ports` -> `application` -> `adapters` -> `infra`
  -> `composition`; the layer table in `docs/ARCHITECTURE.md` ("Layer rules")
  names what each layer holds and what it is denied. `domain` stays pure: no
  Tokio, no I/O, no async. Ports are pure traits, use cases stay generic over
  their ports, and the composition root pins one concrete adapter per port, so
  a wiring error surfaces at `cargo build`. An adapter never calls another
  adapter directly; the call crosses through the use case. No `Box<dyn Trait>`
  on a hot path; an async port uses the `trait-variant` AFIT surface.
- **D-03 Hexagonal layering (block).** Dependencies point one way, with the
  domain free of I/O. Break a cycle and move the import to the allowed direction.
- **D-04 Domain-driven design (block).** Every model element declares its
  tactical role and every bounded-context relationship one strategic kind;
  fix aggregate membership and repository returns.
- **D-06 Fully qualified names (block).** Every first-party production import
  is a full `crate::...` path. No `use x::*;`, no `super::`; glob imports are
  test-only conveniences.
- **D-13 Offline by default (block).** Network access stays behind a port and
  a flag; a missing network falls back to local behaviour.

## Layer dependency table

| Layer | Allowed | Forbidden |
|---|---|---|
| `domain` | `std`, `serde`, `serde_json`, `chrono`, `thiserror`, `schemars`, `bytes` | `tokio`, `russh`, `rmcp`, `axum`, `dashmap` |
| `ports` | `domain`, `bytes`, `chrono`, `std`, `trait_variant` | `tokio`, `russh`, `rmcp`, `axum`, `dashmap` |
| `application` | `domain`, `ports`, `tokio` (`select!`, `spawn`) | `russh`, `rmcp`, `axum`, `dashmap` |
| `adapters` | all runtime crates | `rmcp` (only `notifier/rmcp_*`), `axum` |
| `infra` | `rmcp`, `application`, `domain`, `adapters::notifier::rmcp_peer` | `russh`, `russh_sftp`, `dashmap` |
| `composition` | everything | none (it is the leaf) |

A decision that spans more than one layer or changes a port surface is
recorded as an ADR before the code (P-08).
