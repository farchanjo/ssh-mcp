//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::address::Address;
use crate::domain::agent_id::AgentId;
use crate::domain::credentials::Credentials;
use crate::domain::ids::SessionId;
use crate::domain::policy::ReusePolicy;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone)]
pub struct ConnectRequest {
    /// Optional caller-supplied session id used for the explicit-reuse fast
    /// path. When the id resolves to a healthy session the use case
    /// short-circuits and returns [`crate::application::connect_outcome::ConnectOutcome::Reused`].
    pub explicit_session_id: Option<SessionId>,
    /// Target SSH endpoint.
    pub address: Address,
    /// Login username surfaced into the [`crate::domain::session::SessionEntity`]. Must match the
    /// username embedded in [`Self::credentials`].
    pub username: String,
    /// Authentication material handed straight to the SSH client port.
    pub credentials: Credentials,
    /// Optional override for the connect timeout. Falls back to
    /// [`crate::ports::config::ConfigPort::connect_timeout`] when absent.
    pub timeout_secs: Option<u64>,
    /// Optional override for the maximum retry budget. Surfaced into the
    /// resolved configuration but not consumed by the use case directly —
    /// the SSH client adapter is responsible for honouring it. Recorded so
    /// that future use cases (e.g. a `reconnect_session`) can reuse the
    /// same DTO without losing the override.
    pub max_retries: Option<u32>,
    /// Optional override for the initial retry delay. Same notes as
    /// [`Self::max_retries`].
    pub retry_delay_ms: Option<u64>,
    /// Optional override for SSH zlib compression. `None` defers to
    /// [`crate::ports::config::ConfigPort::compression_enabled`].
    pub compress: Option<bool>,
    /// Optional human-friendly label persisted on the session entity.
    pub name: Option<String>,
    /// `true` when the session must survive the inactivity sweeper.
    pub persistent: bool,
    /// Optional agent grouping. Persisted on the entity and registered in
    /// the secondary index when present.
    pub agent_id: Option<AgentId>,
    /// Reuse strategy applied when identity matches exist.
    pub reuse: ReusePolicy,
}
