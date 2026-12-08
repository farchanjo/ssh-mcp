//! Outcome of an [`crate::infra::mcp::idempotency::IdempotencyCache::get_with_fingerprint`] lookup.

use crate::infra::mcp::idempotency::CachedResponse;
/// Outcome of an [`crate::infra::mcp::idempotency::IdempotencyCache::get_with_fingerprint`] lookup.
#[derive(Debug, Clone)]
pub enum IdempotencyOutcome {
    /// No live entry — the use case must run.
    Miss,
    /// Live entry whose fingerprint matches — replay the cached body.
    Hit(CachedResponse),
    /// Live entry whose fingerprint differs — surface
    /// `IDEMPOTENCY_KEY_MISMATCH` and skip the use case so a stale
    /// response is never replayed for a different argument shape.
    Mismatch,
}
