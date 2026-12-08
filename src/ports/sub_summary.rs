//! Read-only lane summary for `sub_list` / `sub_stats_all`.

use crate::domain::lag_policy::LagPolicy;
use crate::domain::subscriber_stats::SubscriberStats;
use crate::domain::subscription::SubId;
use crate::domain::subscription_lifetime::SubscriptionLifetime;
use crate::ports::resource_kind::ResourceKind;

/// Read-only summary for `sub_list` / `sub_stats_all`.
#[derive(Debug, Clone)]
pub struct SubSummary {
    /// Lane id.
    pub sub_id: SubId,
    /// Resource scheme.
    pub kind: ResourceKind,
    /// Resource id portion of the URI.
    pub resource_id: String,
    /// Canonical URI.
    pub uri: String,
    /// Backpressure strategy.
    pub lag_policy: LagPolicy,
    /// Lifetime model.
    pub lifetime: SubscriptionLifetime,
    /// Whether the lane is currently paused.
    pub paused: bool,
    /// Live stats snapshot.
    pub stats: SubscriberStats,
}

#[cfg(test)]
mod tests {
    use super::SubSummary;
    use crate::domain::lag_policy::LagPolicy;
    use crate::domain::subscriber_stats::SubscriberStats;
    use crate::domain::subscription::SubId;
    use crate::ports::resource_kind::ResourceKind;
    use crate::ports::sub_summary::SubscriptionLifetime;

    #[test]
    fn sub_summary_can_be_constructed_for_rendering() {
        let summary = SubSummary {
            sub_id: SubId::new("s".to_string()),
            kind: ResourceKind::Shell,
            resource_id: "sh-1".to_string(),
            uri: "shell://sh-1/output".to_string(),
            lag_policy: LagPolicy::Snapshot,
            lifetime: SubscriptionLifetime::Manual,
            paused: false,
            stats: SubscriberStats::default(),
        };
        assert_eq!(summary.sub_id.as_str(), "s");
        assert_eq!(summary.kind, ResourceKind::Shell);
        assert!(!summary.paused);
    }
}
