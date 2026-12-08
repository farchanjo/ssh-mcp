//! Arguments for the `ssh_connect` MCP tool.

use crate::infra::mcp::args::connection::ReusePolicy;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Arguments for the `ssh_connect` MCP tool.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SshConnectArgs {
    /// Optional `SESSION_ID` returned by a previous `ssh_connect`. When
    /// provided and the session is still alive (health-check `echo 1`),
    /// short-circuits reuse evaluation and returns it as `REUSED`.
    pub session_id: Option<String>,

    /// SSH server address in the form `host:port` (e.g. `192.168.1.1:22`,
    /// `example.com:2222`). Port defaults to 22 when omitted.
    pub address: String,

    /// SSH username for authentication.
    pub username: String,

    /// Password for password-based authentication. Optional when
    /// `key_path` or an SSH agent (env `SSH_AUTH_SOCK`) is available.
    pub password: Option<String>,

    /// Path to a private key file for key-based authentication. Optional.
    /// Authentication chain order: key -> password -> agent.
    pub key_path: Option<String>,

    /// Connection timeout in seconds. Default: 30. Env:
    /// `SSH_CONNECT_TIMEOUT`.
    #[schemars(default = "default_timeout_secs")]
    pub timeout_secs: Option<u64>,

    /// Maximum retry attempts for transient connection failures.
    /// Default: 3. Env: `SSH_MAX_RETRIES`.
    #[schemars(default = "default_max_retries")]
    pub max_retries: Option<u32>,

    /// Initial delay between retries in milliseconds (exponential
    /// backoff, capped at 10s). Default: 1000. Env: `SSH_RETRY_DELAY_MS`.
    #[schemars(default = "default_retry_delay")]
    pub retry_delay_ms: Option<u64>,

    /// Enable zlib compression for the SSH transport. Default: true.
    /// Env: `SSH_COMPRESSION`.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`). Default: true.
    #[schemars(default = "default_compress")]
    pub compress: Option<bool>,

    /// Optional human-readable name for the session (e.g. `production-db`,
    /// `staging-server`). Surfaces in `ssh_sessions` to help
    /// disambiguate identical hosts.
    pub name: Option<String>,

    /// Keep the session open indefinitely (disables inactivity timeout).
    /// Default: false. Set true for long-lived backends or daemons.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`). Default: false.
    #[schemars(default = "default_persistent")]
    pub persistent: Option<bool>,

    /// Optional `AGENT_ID` for grouping sessions
    /// (e.g. `host-instance-abc123`). Use `ssh_disconnect_agent`
    /// to bulk-disconnect all sessions for an agent.
    pub agent_id: Option<String>,

    /// Reuse policy applied when an existing session matches the
    /// `(host, port, username)` identity triple. Values: `suggest`
    /// (default), `auto`, `force_new`.
    pub reuse: Option<ReusePolicy>,
}

// Schemars 1.2 default-fn helpers. The `#[schemars(default = "fn")]`
// attribute is parsed by serde-derive-internals (see
// `schemars_derive::attr::schemars_to_serde::SERDE_KEYWORDS`), so the
// fn signature must match the field type — i.e. `() -> Option<T>`.
// Schemars then serializes the returned value into the JSON Schema
// `default` keyword via `_schemars_maybe_to_value!` (see
// `schemars_derive/src/schema_exprs.rs:709`).
//
// `clippy::unnecessary_wraps` is allowed here because the `Option<T>`
// return is not stylistic — it's required by serde's contract for
// `default = "fn"` on an `Option<T>` field.
#[expect(
    clippy::unnecessary_wraps,
    reason = "serde requires the fn return type to match the field type Option<T>"
)]
const fn default_timeout_secs() -> Option<u64> {
    Some(30)
}
#[expect(
    clippy::unnecessary_wraps,
    reason = "serde requires the fn return type to match the field type Option<T>"
)]
const fn default_max_retries() -> Option<u32> {
    Some(3)
}
#[expect(
    clippy::unnecessary_wraps,
    reason = "serde requires the fn return type to match the field type Option<T>"
)]
const fn default_retry_delay() -> Option<u64> {
    Some(1000)
}
#[expect(
    clippy::unnecessary_wraps,
    reason = "serde requires the fn return type to match the field type Option<T>"
)]
const fn default_compress() -> Option<bool> {
    Some(true)
}
#[expect(
    clippy::unnecessary_wraps,
    reason = "serde requires the fn return type to match the field type Option<T>"
)]
const fn default_persistent() -> Option<bool> {
    Some(false)
}
