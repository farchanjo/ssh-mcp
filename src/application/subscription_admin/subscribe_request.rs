//! Inbound DTO for `sub_open`.

use crate::domain::filter_rule::FilterRule;
use crate::domain::lag_policy::LagPolicy;
use crate::domain::subscription_lifetime::SubscriptionLifetime;
use crate::ports::notifier::PeerHandle;
use std::sync::Arc;

/// Inbound DTO for `sub_open`.
#[derive(Debug, Clone)]
pub struct SubscribeRequest {
    /// Caller-supplied resource URI.
    pub uri: String,
    /// Lifetime descriptor.
    pub lifetime: SubscriptionLifetime,
    /// Backpressure strategy.
    pub lag_policy: LagPolicy,
    /// Filter rule (regex / level / none).
    pub filter: FilterRule,
    /// Optional rmcp peer to receive `notifications/resources/updated`
    /// events. `None` for transports without a peer concept (NDJSON
    /// daemon).
    pub peer: Option<Arc<dyn PeerHandle>>,
    /// ADR 0012 phase 5 -- client requested inline-push delivery.
    /// Honoured only when the peer advertised the
    /// `experimental.ssh_inline_push` capability at `initialize`;
    /// silently downgrades otherwise.
    pub inline_push: bool,
}
