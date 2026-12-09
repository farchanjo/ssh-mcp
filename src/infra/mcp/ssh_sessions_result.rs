//! `ssh_sessions` payload — current healthy sessions plus an optional bulk-cleanup hint.

use crate::infra::mcp::results::SessionEntry;
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::BTreeMap;

/// Health grouping of a session summary. Closed set: every key renders.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct HealthCountsEntry {
    /// Sessions whose last probe reported them alive.
    pub healthy: usize,
    /// Sessions whose last probe reported them dead.
    pub unhealthy: usize,
    /// Sessions without a health verdict (`probe=false`).
    pub unknown: usize,
}

/// Grouped counts of a session summary.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SessionCountsEntry {
    /// Session count per agent id; sessions without an agent group under
    /// `(none)`.
    pub by_agent: BTreeMap<String, usize>,
    /// Session count per host.
    pub by_host: BTreeMap<String, usize>,
    /// Session count per health verdict.
    pub by_health: HealthCountsEntry,
}

/// `ssh_sessions` payload — current healthy sessions plus an
/// optional bulk-cleanup hint.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshSessionsResult {
    /// Discriminator: always `"ssh_sessions"`.
    pub tool: String,
    /// Always `"ok"` on the success path.
    pub status: String,
    /// Echoed `agent_id` filter (`None` when the caller did not narrow
    /// the request).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id_filter: Option<String>,
    /// Healthy sessions, ordered by the repository's natural order.
    pub sessions: Vec<SessionEntry>,
    /// Number of entries in [`Self::sessions`].
    pub count: usize,
    /// Total session count before the request `max_items` cap was
    /// applied (may exceed `count`).
    pub total: usize,
    /// `true` when the reply is a grouped summary; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<bool>,
    /// Grouped counts over the full filtered set; absent on the detail
    /// path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub counts: Option<SessionCountsEntry>,
    /// Anti-leak nudge surfaced when one agent owns more than the
    /// configured threshold of sessions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// Successor tool calls advertised to the LLM.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<Vec<String>>,
}
