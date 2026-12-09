//! Outbound DTO surfacing every observable result the rmcp tool wrapper must

use crate::domain::ids::SessionId;
use crate::domain::session::SessionEntity;
use std::collections::BTreeMap;

/// Health grouping of a session summary. Closed set: every key renders,
/// zero included, so the block keeps a stable shape.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HealthCounts {
    /// Sessions whose last probe reported them alive.
    pub healthy: usize,
    /// Sessions whose last probe reported them dead.
    pub unhealthy: usize,
    /// Sessions without a health verdict (`probe=false`).
    pub unknown: usize,
}

/// Grouped counts of a session summary. Open keys (`by_agent`, `by_host`)
/// use a `BTreeMap` so the render order is deterministic; sessions without
/// an agent group under `(none)`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionCounts {
    /// Session count per agent id.
    pub by_agent: BTreeMap<String, usize>,
    /// Session count per host.
    pub by_host: BTreeMap<String, usize>,
    /// Session count per health verdict.
    pub by_health: HealthCounts,
}

/// Outbound DTO surfacing every observable result the rmcp tool wrapper must
/// render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListSessionsOutcome {
    /// Healthy sessions ordered newest first, truncated to `max_items`.
    pub healthy: Vec<SessionEntity>,
    /// Ids of sessions removed during the probe because the SSH layer
    /// reported them as dead.
    pub removed_dead: Vec<SessionId>,
    /// Total healthy count **before** the `max_items` truncation. Allows the
    /// caller to render a "showing N of M" hint without losing the unbounded
    /// figure.
    pub total: usize,
    /// Grouped counts over the full filtered set. Present only on the
    /// summary path.
    pub counts: Option<SessionCounts>,
}
