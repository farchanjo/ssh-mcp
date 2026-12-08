//! `ssh_sessions` payload — current healthy sessions plus an optional bulk-cleanup hint.

use crate::infra::mcp::results::SessionEntry;
use schemars::JsonSchema;
use serde::Serialize;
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
    /// `true` when the reply is a count-only summary; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<bool>,
    /// Anti-leak nudge surfaced when one agent owns more than the
    /// configured threshold of sessions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// Successor tool calls advertised to the LLM.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<Vec<String>>,
}
