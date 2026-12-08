//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::ids::SessionId;
use crate::domain::lifecycle_policy::LifecyclePolicy;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone)]
pub struct OpenShellRequest {
    /// Session that hosts the spawned PTY channel.
    pub session_id: SessionId,
    /// Optional `TERM` value. Defaults to `xterm` (see [`crate::application::open_shell::DEFAULT_TERM`]).
    pub term: Option<String>,
    /// Optional PTY width in columns. Defaults to 80.
    pub cols: Option<u32>,
    /// Optional PTY height in rows. Defaults to 24.
    pub rows: Option<u32>,
    /// Optional inactivity TTL override in whole seconds. When supplied
    /// the value replaces whatever default the SSH adapter stamped on
    /// the entity. `None` defers to the adapter / config default.
    pub inactivity_ttl_secs: Option<u64>,
    /// Optional rolling output-buffer size override in bytes. Same
    /// semantics as [`Self::inactivity_ttl_secs`].
    pub max_buffer_size: Option<u64>,
    /// v5 Phase 3 — optional lifecycle policy override. `None` keeps
    /// the v4 default ([`LifecyclePolicy::default()`]).
    pub lifecycle_policy: Option<LifecyclePolicy>,
}
