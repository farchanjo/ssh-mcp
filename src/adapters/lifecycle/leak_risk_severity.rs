//! Severity tier.

/// Severity tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LeakRiskSeverity {
    /// `WARN: SUB_LEAK_RISK` — resource stayed Owned past the warn
    /// threshold.
    Warn,
    /// Hard-close fired through `force_close`.
    Kill,
}
