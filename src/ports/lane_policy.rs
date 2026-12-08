//! Caller-controllable knobs that flow into a lane at registration time.

use crate::domain::filter_rule::FilterRule;
use crate::domain::lag_policy::LagPolicy;
use crate::domain::subscription_lifetime::SubscriptionLifetime;
use crate::ports::notifier::PeerHandle;
use std::sync::Arc;

/// Caller-controllable knobs that flow into the lane at registration
/// time. Phase 3 expands the surface with auth-class metadata; Phase
/// 2 keeps the struct minimal so the new wire surface stays stable.
#[derive(Debug, Default, Clone)]
pub struct LanePolicy {
    /// Backpressure strategy when the lane mpsc fills.
    pub lag_policy: LagPolicy,
    /// Lifetime model.
    pub lifetime: SubscriptionLifetime,
    /// Filter pipeline.
    pub filter: FilterRule,
    /// Per-lane mpsc capacity. `0` means "use the configured default".
    pub buffer_size: usize,
    /// Optional rmcp peer the lane should notify on producer events.
    /// `None` for transports without a peer concept (NDJSON daemon).
    pub peer: Option<Arc<dyn PeerHandle>>,
}

#[cfg(test)]
mod tests {
    use super::LanePolicy;
    use crate::domain::filter_rule::FilterRule;
    use crate::domain::lag_policy::LagPolicy;
    use crate::ports::lane_policy::SubscriptionLifetime;

    #[test]
    fn lane_policy_default_uses_snapshot_and_manual() {
        let p = LanePolicy::default();
        assert_eq!(p.lag_policy, LagPolicy::Snapshot);
        assert_eq!(p.lifetime, SubscriptionLifetime::Manual);
        assert_eq!(p.filter, FilterRule::None);
        assert_eq!(p.buffer_size, 0);
    }
}
