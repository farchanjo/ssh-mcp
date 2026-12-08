//! Parameters for the `daemon` subcommand. Every field is optional; each maps to an env-var override.

/// Parameters for the `daemon` subcommand. Every field is optional;
/// each maps to an env-var override (see `docs/DAEMON.md`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DaemonArgs {
    /// Optional explicit `SSH_NDJSON_LINE_MAX` override.
    pub line_max: Option<usize>,
    /// Optional explicit `SSH_HEARTBEAT_INTERVAL_S` override.
    pub heartbeat_secs: Option<u64>,
    /// Optional explicit `SSH_DAEMON_STATS_INTERVAL_S` override.
    pub stats_secs: Option<u64>,
}
