//! Typed Rust output structs for the v4.8 `output_schema` advertisement.
//!
//! Each struct mirrors the runtime `structured_content` payload of the
//! associated tool's success path. Wired through the rmcp `#[tool]`
//! macro's `output_schema = ...` attribute to publish a JSON Schema on
//! the `tools/list` response — smaller LLMs can validate the structured
//! payload they receive against the advertised schema without hard-coding
//! any field names.
//!
//! ## Coverage
//!
//! v4.8 lifts schema coverage to **all 21 MCP tools** (or 20 without the
//! `port_forward` Cargo feature). v4.7 shipped only six (`ssh_connect`,
//! `ssh_exec`, `ssh_exec_output`, `ssh_shell_open`,
//! `ssh_shell_read`, `ssh_transfer_progress`) plus the three
//! v4.7-step3 additions (`ssh_run`, `ssh_exec_batch`,
//! `ssh_disconnect_many`); the remaining 12 tools now advertise typed
//! schemas mirroring their `structured_content` payload byte-for-byte.
//! The Markdown body is unchanged.
//!
//! ## Stability
//!
//! Every struct is `#[non_exhaustive]` so callers cannot match
//! exhaustively across versions; new optional fields can be added
//! without bumping the major version. Optional fields use
//! `#[serde(skip_serializing_if = "Option::is_none")]` so absent values
//! are not surfaced as JSON `null` on the wire.
use schemars::JsonSchema;
use serde::Serialize;

/// One per-session entry surfaced in `ssh_sessions` (and embedded
/// in [`SshConnectResult`] when `status = "suggested"`).
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SessionEntry {
    /// Stable session id.
    pub session_id: String,
    /// Resolved host portion of the SSH endpoint.
    pub host: String,
    /// Resolved port (defaults to 22).
    pub port: u16,
    /// SSH login user.
    pub username: String,
    /// Optional grouping identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// Optional caller-supplied display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// RFC 3339 timestamp of when the session was first established.
    pub connected_at: String,
    /// Last health-check verdict; `null` until the first check fires.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub healthy: Option<bool>,
    /// Whether SSH zlib compression was negotiated.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    pub compression_enabled: bool,
}

// ---------------------------------------------------------------------------
// v5.2 — Serial transport (ADR 0009)
// ---------------------------------------------------------------------------

/// One per-command entry surfaced by [`SshCommandsResult`].
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct CommandEntry {
    /// Stable command id.
    pub command_id: String,
    /// Owning session id.
    pub session_id: String,
    /// Verbatim command line.
    pub command: String,
    /// One of `"running"`, `"completed"`, `"cancelled"`, `"failed"`.
    pub status: String,
    /// RFC 3339 timestamp of when the command was spawned.
    pub started_at: String,
}

/// Status grouping of a command summary. Closed set: every key renders.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct CommandStatusCountsEntry {
    /// Commands still executing.
    pub running: usize,
    /// Commands that terminated successfully.
    pub completed: usize,
    /// Commands cancelled by the caller.
    pub cancelled: usize,
    /// Commands that failed.
    pub failed: usize,
}

/// Grouped counts of a command summary.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct CommandCountsEntry {
    /// Count per status.
    pub by_status: CommandStatusCountsEntry,
}

/// `ssh_commands` payload — async command inventory snapshot.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshCommandsResult {
    /// Discriminator: always `"ssh_commands"`.
    pub tool: String,
    /// Always `"ok"` on the success path.
    pub status: String,
    /// Tracked commands matching the optional filters.
    pub commands: Vec<CommandEntry>,
    /// Number of entries in [`Self::commands`].
    pub count: usize,
    /// Total count before the request `max_items` cap was applied
    /// (may exceed `count`).
    pub total: usize,
    /// `true` when the reply is a grouped summary; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<bool>,
    /// Grouped counts over the full filtered set; absent on the detail
    /// path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub counts: Option<CommandCountsEntry>,
}

/// One per-id entry surfaced by [`SshDisconnectManyResult`].
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshDisconnectManyEntry {
    /// Echoed session id.
    pub session_id: String,
    /// `"ok"` on a successful disconnect, `"error"` otherwise.
    pub status: String,
    /// v4.5 wire error code when `status = "error"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Human-readable reason when `status = "error"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// `ssh_disconnect_many` payload — best-effort bulk disconnect.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshDisconnectManyResult {
    /// Discriminator: always `"ssh_disconnect_many"`.
    pub tool: String,
    /// Always `"ok"` — per-id failures surface inside `results`.
    pub status: String,
    /// Per-id outcome list.
    pub results: Vec<SshDisconnectManyEntry>,
    /// Number of successfully disconnected sessions.
    pub disconnected: usize,
    /// Number of sessions that returned an error.
    pub failed: usize,
}

/// One per-command entry surfaced by [`SshExecBatchResult`].
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
#[allow(
    clippy::struct_excessive_bools,
    reason = "stdout_truncated/stderr_truncated/timed_out describe distinct observables on a single per-command snapshot; collapsing them hurts the wire schema"
)]
pub struct SshExecuteBatchEntry {
    /// 0-based index into the input commands array.
    pub index: usize,
    /// Verbatim command line.
    pub command: String,
    /// One of `"completed"`, `"timeout"`, `"failed"`, `"cancelled"`,
    /// `"skipped"`.
    pub status: String,
    /// Newly minted command id (absent on `"skipped"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command_id: Option<String>,
    /// Captured exit code (absent for non-`"completed"` entries).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// Stdout snapshot.
    pub stdout: String,
    /// Stderr snapshot.
    pub stderr: String,
    /// `true` when the stdout snapshot dropped trailing bytes.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    pub stdout_truncated: bool,
    /// `true` when the stderr snapshot dropped trailing bytes.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    pub stderr_truncated: bool,
    /// `true` when the per-command wait budget fired before
    /// completion.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    pub timed_out: bool,
    /// Optional error description when the command failed before
    /// producing an exit status.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// `ssh_exec_batch` payload — sequential execution of multiple
/// commands against a single session.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshExecBatchResult {
    /// Discriminator: always `"ssh_exec_batch"`.
    pub tool: String,
    /// `"ok"` when every command ran (regardless of exit code) or
    /// `"halted"` when stop-on-failure short-circuited the loop.
    pub status: String,
    /// Owning session.
    pub session_id: String,
    /// Per-command outcome list, ordered by `index`.
    pub results: Vec<SshExecuteBatchEntry>,
    /// Total number of input commands.
    pub total: usize,
    /// Number of commands actually executed (may be less than
    /// `total` when `status = "halted"`).
    pub executed: usize,
}

/// Successful `ssh_connect` payload (covers `ok`, `reused`, `suggested`).
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshConnectResult {
    /// Discriminator: always `"ssh_connect"`.
    pub tool: String,
    /// `"ok"` for a fresh connect, `"reused"` for a healthy match, or
    /// `"suggested"` when the caller must pick from the matches list.
    pub status: String,
    /// Newly-minted (or reused) session id. Absent on `"suggested"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// Resolved host portion of the SSH endpoint.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// Resolved port (defaults to 22).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    /// SSH login user.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    /// Optional grouping identifier for bulk-cleanup via
    /// `ssh_disconnect_agent`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// Optional caller-supplied display name echoed from the request.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Number of retry attempts consumed during the handshake.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry: Option<u32>,
    /// Whether SSH zlib compression was negotiated.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compression_enabled: Option<bool>,
    /// Whether the session opted out of the inactivity sweeper.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub persistent: Option<bool>,
    /// RFC 3339 deadline; `null` when `persistent = true` or the
    /// inactivity timeout is zero.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
    /// Number of stale duplicate sessions evicted on the connect path
    /// (only emitted on `status = "ok"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaced: Option<usize>,
    /// Match list surfaced when `status = "suggested"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matches: Option<Vec<SessionEntry>>,
    /// Count of entries in [`Self::matches`] (only set on `"suggested"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    /// Successor tool calls advertised to the LLM.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<Vec<String>>,
}
