//! Outbound DTO for `sub_open`.

use crate::domain::lag_policy::LagPolicy;
use crate::domain::subscription::SubId;
use crate::domain::subscription_lifetime::SubscriptionLifetime;

/// Outbound DTO for `sub_open`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscribeOutcome {
    /// Newly minted lane id.
    pub sub_id: SubId,
    /// Canonical URI keyed against the lane.
    pub uri: String,
    /// Lifetime descriptor (echoed back to the caller for confirmation).
    pub lifetime: SubscriptionLifetime,
    /// Active lag policy.
    pub lag_policy: LagPolicy,
    /// Resolved grace window in ms (0 when not applicable).
    pub grace_ms: u32,
    /// ADR 0012 phase 5 -- whether the caller requested inline-push
    /// delivery. Echoes the wire flag verbatim regardless of the
    /// capability-handshake outcome.
    pub inline_push_requested: bool,
    /// ADR 0012 phase 5 -- whether the server honoured the request
    /// after the capability check. `false` when the request was
    /// silently downgraded.
    pub inline_push_honored: bool,
}
