//! `SUB_LEAK_RISK` alert vocabulary.
//!
//! The [`crate::adapters::lifecycle::leak_watcher`] produces these alerts;
//! this module owns the alert shape, its severity tiers, the read-only
//! probe trait and the canonical-URI helper shared by the leak-warn
//! bridge and the list-render surfaces.

use crate::application::read_resource::canonical_uri;
use crate::ports::subscriber_registry::ResourceKind;

/// Alert emitted when a resource crosses the warn / kill threshold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeakRiskAlert {
    /// Resource scheme.
    pub kind: ResourceKind,
    /// Resource id portion of the URI.
    pub resource_id: String,
    /// Age of the resource (milliseconds) at the moment of detection.
    pub age_ms: u64,
    /// Severity tier — `Warn` fires at `SSH_SUB_LEAK_RISK_WARN_S`,
    /// `Kill` fires at `SSH_SUB_LEAK_RISK_KILL_S` (when >= 1).
    pub severity: LeakRiskSeverity,
}

/// Severity tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LeakRiskSeverity {
    /// `WARN: SUB_LEAK_RISK` — resource stayed Owned past the warn
    /// threshold.
    Warn,
    /// Hard-close fired through `force_close`.
    Kill,
}

/// Read-only snapshot of currently-flagged resources.
///
/// Implemented by [`crate::adapters::lifecycle::leak_watcher::LeakWatcher`]
/// in production and by fakes in tests so list-style render paths can
/// attach `WARN: SUB_LEAK_RISK ...` lines without depending on the
/// concrete adapter.
pub trait LeakWatcherProbe: Send + Sync + 'static {
    /// Return every alert currently in effect. Order is unspecified —
    /// callers that need stable ordering should sort by `(kind, resource_id)`.
    fn current_alerts(&self) -> Vec<LeakRiskAlert>;

    /// Return the alert in effect for `(kind, resource_id)` if any.
    fn alert_for(&self, kind: ResourceKind, resource_id: &str) -> Option<LeakRiskAlert>;

    /// Return the alert in effect for the resource addressed by
    /// `canonical_uri` (e.g. `shell://abc/output`). `None` when the URI
    /// is unparseable or no alert is in effect.
    fn alert_for_uri(&self, uri: &str) -> Option<LeakRiskAlert>;
}

/// Build the canonical URI for the resource flagged by `alert`. Helper
/// shared by the leak-warn bridge + list render injection so both
/// surfaces emit the same `shell://<id>/output` form.
#[must_use]
pub fn alert_canonical_uri(alert: &LeakRiskAlert) -> String {
    canonical_uri(alert.kind, &alert.resource_id)
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "tests use unwrap for brevity per AGENTS.md test policy"
)]
mod tests {
    use super::{LeakRiskAlert, LeakRiskSeverity, alert_canonical_uri};
    use crate::ports::subscriber_registry::ResourceKind;

    #[test]
    fn leak_risk_alert_eq_is_field_wise() {
        let a = LeakRiskAlert {
            kind: ResourceKind::Shell,
            resource_id: "x".to_string(),
            age_ms: 1_000,
            severity: LeakRiskSeverity::Warn,
        };
        let b = a.clone();
        assert_eq!(a, b);
    }

    #[test]
    fn alert_canonical_uri_emits_canonical_form() {
        let alert = LeakRiskAlert {
            kind: ResourceKind::Command,
            resource_id: "abc".to_string(),
            age_ms: 1_000,
            severity: LeakRiskSeverity::Warn,
        };
        assert_eq!(alert_canonical_uri(&alert), "command://abc/output");
    }
}
