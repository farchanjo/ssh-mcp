//! Caller-controllable knobs for refcount-driven resource release.

use crate::domain::lifecycle::DEFAULT_GRACE_MS;
use serde::{Deserialize, Serialize};

/// Caller-controllable knobs that tweak how the adapter releases a
/// resource when its subscriber count reaches zero.
///
/// `Default` mirrors the v4 behaviour: refcount-driven release is
/// **disabled** so existing tools keep their explicit close semantics
/// while v5 phases roll out incrementally.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LifecyclePolicy {
    /// When `true`, the adapter arms a grace timer the moment the
    /// subscriber count drops to zero and closes the resource if nobody
    /// re-attaches before the timer fires. When `false`, the resource is
    /// kept alive until an explicit close path runs (v4 default).
    pub release_when_no_subs: bool,
    /// Duration of the grace window in milliseconds. Honoured only when
    /// [`Self::release_when_no_subs`] is `true`.
    pub grace_ms: u32,
    /// When `true`, the adapter notifies the cascade coordinator
    /// (`crate::adapters::lifecycle::cascade`) as soon as the resource
    /// closes so the owning session can trigger an automatic disconnect
    /// once its active-resource refcount hits zero. Disabled by default
    /// so legacy callers do not see surprising session teardowns.
    pub cascade_session: bool,
}

impl Default for LifecyclePolicy {
    fn default() -> Self {
        Self {
            release_when_no_subs: false,
            grace_ms: DEFAULT_GRACE_MS,
            cascade_session: false,
        }
    }
}

impl LifecyclePolicy {
    /// Convenience constructor for the v5 opt-in shape: refcount-driven
    /// release with the default grace window.
    #[must_use]
    pub const fn release_default_grace() -> Self {
        Self {
            release_when_no_subs: true,
            grace_ms: DEFAULT_GRACE_MS,
            cascade_session: false,
        }
    }

    /// Convenience constructor that opts in to the cascade hook on top
    /// of the default release behaviour.
    #[must_use]
    pub const fn release_with_cascade() -> Self {
        Self {
            release_when_no_subs: true,
            grace_ms: DEFAULT_GRACE_MS,
            cascade_session: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LifecyclePolicy;
    use crate::domain::lifecycle_policy::DEFAULT_GRACE_MS;

    #[test]
    fn policy_default_disables_refcount_release() {
        let p = LifecyclePolicy::default();
        assert!(!p.release_when_no_subs);
        assert_eq!(p.grace_ms, DEFAULT_GRACE_MS);
        assert!(!p.cascade_session);
    }

    #[test]
    fn release_default_grace_helper_enables_release_only() {
        let p = LifecyclePolicy::release_default_grace();
        assert!(p.release_when_no_subs);
        assert_eq!(p.grace_ms, DEFAULT_GRACE_MS);
        assert!(!p.cascade_session);
    }

    #[test]
    fn release_with_cascade_helper_enables_release_and_cascade() {
        let p = LifecyclePolicy::release_with_cascade();
        assert!(p.release_when_no_subs);
        assert_eq!(p.grace_ms, DEFAULT_GRACE_MS);
        assert!(p.cascade_session);
    }

    #[test]
    fn policy_is_copy_and_hashable() {
        let p = LifecyclePolicy::default();
        let q = p;
        assert_eq!(p, q);
        let mut set = std::collections::HashSet::new();
        set.insert(p);
        set.insert(q);
        assert_eq!(set.len(), 1);
    }

    #[test]
    fn policy_serde_round_trips_default() {
        let p = LifecyclePolicy::default();
        let json = serde_json::to_string(&p).expect("ser");
        let back: LifecyclePolicy = serde_json::from_str(&json).expect("de");
        assert_eq!(back, p);
    }

    #[test]
    fn policy_serde_round_trips_release_variant() {
        let p = LifecyclePolicy::release_default_grace();
        let json = serde_json::to_string(&p).expect("ser");
        let back: LifecyclePolicy = serde_json::from_str(&json).expect("de");
        assert_eq!(back, p);
    }

    #[test]
    fn policy_serde_carries_grace_ms_field() {
        let mut p = LifecyclePolicy::release_default_grace();
        p.grace_ms = 10_000;
        let json = serde_json::to_string(&p).expect("ser");
        assert!(
            json.contains("\"grace_ms\":10000"),
            "json missing grace_ms: {json}"
        );
    }

    #[test]
    fn policy_clone_creates_independent_copy() {
        let original = LifecyclePolicy::release_default_grace();
        let mut twin = original;
        twin.grace_ms = 10_000;
        assert_eq!(
            original.grace_ms,
            crate::domain::lifecycle::DEFAULT_GRACE_MS
        );
        assert_eq!(twin.grace_ms, 10_000);
    }

    #[test]
    fn policy_grace_ms_can_be_zero_for_immediate_release() {
        let mut p = LifecyclePolicy::release_default_grace();
        p.grace_ms = 0;
        assert_eq!(p.grace_ms, 0);
    }

    #[test]
    fn policy_grace_ms_supports_long_windows() {
        let mut p = LifecyclePolicy::release_default_grace();
        p.grace_ms = u32::MAX;
        assert_eq!(p.grace_ms, u32::MAX);
    }

    #[test]
    fn lifecycle_policy_implements_debug_for_logging() {
        let p = LifecyclePolicy::default();
        let dbg = format!("{p:?}");
        assert!(dbg.contains("LifecyclePolicy"));
    }
}
