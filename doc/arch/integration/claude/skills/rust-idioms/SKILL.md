---
name: rust-idioms
description: How Rust is written in ssh-mcp - the DomainError enum and error mapping, trait-variant AFIT ports, generic use cases, composition type aliases, id newtypes, policy enums and serde/schemars derives - with the file to copy for each. Use when adding a type, port, use case, adapter or error.
---
# Rust idioms in ssh-mcp

Edition 2024, MSRV 1.99, single crate (`ssh_mcp` lib plus three bins).
Lints are in the `rust-lints` skill; layering in `.claude/rules/architecture.md`.

## Errors

- One domain error: `DomainError` in `src/domain/error.rs`
  (`#[derive(Debug, Clone, PartialEq, Eq, Error)]`, `thiserror`). Variant shapes:
  tuple over an id newtype (`SessionNotFound(SessionId)`), `String` message,
  struct with fields. Nested errors use `#[error(transparent)] Auth(#[from] AuthError)`
  so `?` converts.
- Categories (`AUTH`, `TRANSPORT`, `REMOTE`, `RESOURCE`, `POLICY`, `STATE`,
  `INTERNAL`) and retry semantics live in `docs/adr/0007-error-taxonomy.md`,
  not in a Rust enum. Only TRANSPORT retries automatically (backoff capped at 10 s).
- Adapters map foreign errors at the boundary:
  `.map_err(|e| DomainError::Variant(format!("TAG: ...{e}")))?`. A tag prefix
  lets infra promote a specific wire code.
- Infra renders: `classify_error` (`src/infra/mcp/tool_router.rs`) peels tags
  (`ARG_TAGS`, `TRANSPORT_TAGS`, `SFTP_TAGS`) into `(code, reason, detail)`;
  `render_tool_error` builds the three-line error plus its structured twin;
  `render_tool_error_smart` adds closest-match ids on NOT_FOUND;
  `src/infra/mcp/error_detail.rs::detail_for` gives the per-category hint.
- Every fallible port method documents `# Errors`.

## Ports and use cases

- Async port:
  `#[trait_variant::make(SessionRepository: Send)] pub trait LocalSessionRepository: Sync { async fn ... }`
  (`src/ports/session_repo.rs`). Sync port: plain `Send + Sync + 'static` trait
  (`src/ports/clock.rs`).
- Use case: generic struct over its ports with `where` bounds, `Arc<P>` fields,
  `const fn new`, returns `Result<_, DomainError>` (`src/application/connect_session.rs`).
- Cold-path dyn slice: `LaneAdmin` returns
  `LaneFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>` and is held as
  `Arc<dyn LaneAdmin>` (`src/ports/subscriber_lane.rs`,
  `src/application/subscription_admin.rs`). The hot path stays on the static
  `SubscriberLanePort`/`SubscriberLaneAsync`.
- Optional collaborators are injected with `with_*` builders
  (`src/application/execute_command.rs`).
- Composition pins one adapter per port with private aliases
  (`type ConcreteSsh = RusshAdapter;`) feeding `pub type ProdUseCases = UseCases<...>`
  (`src/composition/prod.rs`).

## Types

- Id newtype: `String` wrapper with
  `#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]`,
  `#[serde(transparent)]`, `#[must_use] const fn new`, `as_str`, `into_inner`,
  `Display` writing the inner value. Written by hand, no macro
  (`src/domain/ids.rs`, `src/domain/rsync_ids.rs`). Ids are UUID v7 strings
  from the `IdGenerator` port (`src/adapters/id_generator/uuid.rs`).
- Policy enum: `#[derive(Default)]` with `#[default]` on one variant,
  `#[serde(rename_all = "snake_case")]`, optional `tag = "kind"`
  (`src/domain/subscription.rs`).
- Validating constructor returns `Result<Self, XError>` (`src/domain/identity.rs`).
- The domain depends only on `std`, `serde`, `serde_json`, `chrono`,
  `thiserror`, `schemars`, `bytes`.

## Templates

| New thing | Copy |
|---|---|
| Async port | `src/ports/session_repo.rs` |
| Dyn-safe cold-path port | `src/ports/subscriber_lane.rs` (`LaneAdmin`) |
| Use case with its tests | `src/application/connect_session.rs` |
| Id newtype | `src/domain/rsync_ids.rs` |
| Error variant and its wire code | `src/domain/error.rs`, `classify_error` in `src/infra/mcp/tool_router.rs`, `src/infra/mcp/error_detail.rs` |
| Deterministic fake adapter | `src/adapters/clock/fake.rs` with the gate in `src/adapters/clock/mod.rs` |
