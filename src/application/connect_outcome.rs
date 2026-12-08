//! Outbound DTO surfacing every observable result the rmcp tool wrapper

use crate::domain::session::SessionEntity;
use std::time::Duration;

/// Outbound DTO surfacing every observable result the rmcp tool wrapper
/// must render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectOutcome {
    /// A fresh session was opened. `replaced` counts the unhealthy identity
    /// matches that were disconnected before the new connection. `retries`
    /// echoes the number of retry attempts the SSH client adapter
    /// consumed during the handshake.
    Connected {
        /// Newly persisted session entity.
        session: SessionEntity,
        /// Count of unhealthy matches purged before the fresh connect.
        replaced: usize,
        /// Retry attempts consumed by the SSH client adapter.
        retries: u32,
        /// Whether the session must survive the inactivity sweeper.
        /// Sourced from [`crate::application::connect_request::ConnectRequest::persistent`].
        persistent: bool,
        /// Configured inactivity timeout. Used by the renderer to compute
        /// the `EXPIRES_AT` line so LLMs can ping before the TTL fires.
        /// Skipped in the render when `persistent = true`.
        inactivity_timeout: Duration,
    },
    /// An existing session was reused (either via explicit id or via the
    /// [`crate::domain::policy::ReusePolicy::Auto`] path).
    Reused {
        /// The reused session entity, with its `last_health_check` /
        /// `healthy` fields refreshed.
        session: SessionEntity,
        /// Whether the original connect request was persistent. The use
        /// case treats reused sessions as non-persistent unless the caller
        /// supplied an `explicit_session_id` plus `persistent = true`,
        /// matching the way the SSH adapter scopes the inactivity sweeper.
        persistent: bool,
        /// Configured inactivity timeout, mirrored into the response so
        /// the LLM can ping before TTL fires.
        inactivity_timeout: Duration,
    },
    /// One or more identity matches were found under
    /// [`crate::domain::policy::ReusePolicy::Suggest`]; the caller decides whether to reuse one.
    Suggested {
        /// Healthy matches, newest first (or owned-first when
        /// [`crate::application::connect_request::ConnectRequest::agent_id`] is supplied).
        matches: Vec<SessionEntity>,
    },
}
