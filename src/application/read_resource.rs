//! Use case: read the current snapshot of a ssh-mcp resource URI.
//!
//! Translates the legacy v3 `read_resource_impl` into a
//! hexagonal use case orchestrating the URI parser, the four/five
//! repositories, the [`OutputStreamPort`] (for the byte-stream resources:
//! shell + command), and the [`SubscriberRegistryPort`] (for cursor
//! advancement and `last_seq` snapshots).
//!
//! # URI parsing
//!
//! The use case re-parses the v3 wire format directly via
//! [`parse_uri`]; we deliberately do not depend on
//! the legacy `parse_resource_uri` helper because the v3 module pulled
//! rmcp types into scope; H17.6 P3 has now removed it entirely.
//!
//! Supported URIs (mirrors v3 verbatim):
//!
//! - `shell://<id>/output[?cursor=auto|<N>|0]`
//! - `command://<id>/output[?cursor=auto|<N>|0]`
//! - `transfer://<id>/progress`        (no cursor — point-in-time)
//! - `session://<id>/health`           (no cursor — point-in-time)
//! - `forward://<id>/events[?cursor=auto|<N>|0]`
//!
//! # Cursor semantics
//!
//! `?cursor=auto` consults the per-(peer, uri) byte cursor stored in the
//! [`SubscriberRegistryPort`]. `?cursor=<N>` overrides the start offset
//! to an absolute byte position. `?cursor=0` (or no `?cursor`) resets to
//! a full snapshot. After serving the slice the use case bumps the
//! per-peer cursor to the new tail through
//! [`SubscriberRegistryPort::advance_peer_byte_cursor`] so the next
//! `?cursor=auto` read sees only fresh bytes.
//!
//! # Concurrency contract
//!
//! Every `.await` is driven against owned types; the use case never
//! holds a [`dashmap::DashMap`] guard across an await point.

use std::error::Error as StdError;
use std::fmt;
use std::sync::Arc;

use bytes::Bytes;
use serde_json::json;

use crate::domain::error::DomainError;
use crate::domain::ids::{CommandId, PeerId, SessionId, ShellId, TransferId};
use crate::ports::command_repo::CommandRepository;
use crate::ports::output_stream::OutputStreamPort;
use crate::ports::session_repo::SessionRepository;
use crate::ports::shell_repo::ShellRepository;
use crate::ports::subscriber_registry::{ResourceKind, SubscriberRegistryPort};
use crate::ports::transfer_repo::TransferRepository;

#[cfg(feature = "port_forward")]
use crate::domain::ids::ForwardId;
use crate::ports::forward_repo::ForwardRepository;

/// Default per-read payload cap in bytes.
const DEFAULT_MAX_READ_BYTES: usize = 64 * 1024;

/// `?cursor=` mode requested by the inbound caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorMode {
    /// Per-peer cursor stored in the subscription registry.
    Auto,
    /// Absolute byte offset.
    At(u64),
    /// Full snapshot (no cursor / `?cursor=0`).
    Snapshot,
}

/// Parsed view of a ssh-mcp resource URI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedUri {
    /// Resource scheme.
    pub kind: ResourceKind,
    /// Resource id portion of the URI.
    pub id: String,
    /// Cursor mode requested by the caller.
    pub cursor: CursorMode,
}

/// Errors returned by [`parse_uri`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// Scheme is not one of the five ssh-mcp schemes.
    BadScheme(String),
    /// The path portion does not contain a non-empty resource id.
    MissingId,
    /// The id segment contains characters outside the safe charset
    /// (`[A-Za-z0-9_-]+`). Rejecting unsafe ids at parse time
    /// prevents downstream URI matching, debouncer-key collisions, and
    /// shell-escaping pitfalls.
    BadIdCharset(String),
    /// The sub-path does not match the scheme (e.g. `shell://abc/progress`).
    BadSubPath {
        /// Expected sub-path.
        expected: &'static str,
        /// Sub-path observed in the URI.
        got: String,
    },
    /// `?cursor=` value is not `auto`, `0`, or a valid `u64`.
    BadCursor(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadScheme(scheme) => write!(
                f,
                "unsupported scheme {scheme:?}: expected one of shell, command, transfer, session, forward, serial"
            ),
            Self::MissingId => write!(f, "resource URI is missing the resource id segment"),
            Self::BadIdCharset(id) => write!(
                f,
                "resource id {id:?} contains unsafe characters: only [A-Za-z0-9_-] allowed"
            ),
            Self::BadSubPath { expected, got } => {
                write!(f, "expected sub-path {expected:?} but found {got:?}")
            }
            Self::BadCursor(value) => write!(
                f,
                "invalid ?cursor= value {value:?}: expected auto, 0, or a non-negative integer"
            ),
        }
    }
}

impl StdError for ParseError {}

const fn sub_path_of(kind: ResourceKind) -> &'static str {
    match kind {
        ResourceKind::Shell | ResourceKind::Command | ResourceKind::Serial => "output",
        ResourceKind::Transfer | ResourceKind::Rsync => "progress",
        ResourceKind::Session => "health",
        ResourceKind::Forward => "events",
    }
}

const fn scheme_of(kind: ResourceKind) -> &'static str {
    match kind {
        ResourceKind::Shell => "shell",
        ResourceKind::Command => "command",
        ResourceKind::Transfer => "transfer",
        ResourceKind::Session => "session",
        ResourceKind::Forward => "forward",
        ResourceKind::Serial => "serial",
        ResourceKind::Rsync => "rsync",
    }
}

/// Build the canonical (no-cursor) URI for a `(kind, id)` pair.
#[must_use]
pub fn canonical_uri(kind: ResourceKind, id: &str) -> String {
    format!("{}://{}/{}", scheme_of(kind), id, sub_path_of(kind))
}

/// Parse a ssh-mcp resource URI. Pure function; performs no IO.
///
/// # Errors
///
/// Returns [`ParseError`] when the URI does not match one of the five
/// ssh-mcp resource schemes, when the resource id is missing, when the
/// sub-path does not match the scheme, or when the optional `?cursor=`
/// query carries an invalid value.
pub fn parse_uri(uri: &str) -> Result<ParsedUri, ParseError> {
    let (scheme, rest) = uri
        .split_once("://")
        .ok_or_else(|| ParseError::BadScheme(uri.to_string()))?;
    let kind = parse_scheme(scheme)?;
    let (path, query) = rest
        .split_once('?')
        .map_or((rest, None), |(p, q)| (p, Some(q)));
    let (id, sub_path) = path.split_once('/').ok_or(ParseError::MissingId)?;
    if id.is_empty() {
        return Err(ParseError::MissingId);
    }
    if !is_safe_id(id) {
        return Err(ParseError::BadIdCharset(id.to_string()));
    }
    let expected = sub_path_of(kind);
    if sub_path != expected {
        return Err(ParseError::BadSubPath {
            expected,
            got: sub_path.to_string(),
        });
    }
    let cursor = query.map_or(Ok(CursorMode::Snapshot), parse_cursor_query)?;
    Ok(ParsedUri {
        kind,
        id: id.to_string(),
        cursor,
    })
}

/// Reject URI ids that contain anything other than `[A-Za-z0-9_-]`.
/// Keeps debouncer keys, shell escaping, log lines, and downstream URI
/// matching predictable. `UUIDv7` ids and the legacy `snake_case` ids
/// emitted by the system fit comfortably inside this charset.
fn is_safe_id(id: &str) -> bool {
    id.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn parse_scheme(scheme: &str) -> Result<ResourceKind, ParseError> {
    match scheme {
        "shell" => Ok(ResourceKind::Shell),
        "command" => Ok(ResourceKind::Command),
        "transfer" => Ok(ResourceKind::Transfer),
        "session" => Ok(ResourceKind::Session),
        "forward" => Ok(ResourceKind::Forward),
        "serial" => Ok(ResourceKind::Serial),
        "rsync" => Ok(ResourceKind::Rsync),
        other => Err(ParseError::BadScheme(other.to_string())),
    }
}

fn parse_cursor_query(query: &str) -> Result<CursorMode, ParseError> {
    for pair in query.split('&') {
        if let Some(value) = pair.strip_prefix("cursor=") {
            return cursor_value(value);
        }
    }
    Ok(CursorMode::Snapshot)
}

fn cursor_value(value: &str) -> Result<CursorMode, ParseError> {
    if value == "auto" {
        return Ok(CursorMode::Auto);
    }
    if value == "0" {
        return Ok(CursorMode::Snapshot);
    }
    value
        .parse::<u64>()
        .map(CursorMode::At)
        .map_err(|_parse_err| ParseError::BadCursor(value.to_string()))
}

/// Inbound DTO. The peer id is required even for stateless resources so
/// the inbound adapter (etapa H16) can reuse the same plumbing it wires
/// for [`crate::application::subscribe_resource`].
#[derive(Debug, Clone)]
pub struct ReadResourceRequest {
    /// Caller-supplied URI.
    pub uri: String,
    /// Stable peer id used for `?cursor=auto` cursor tracking.
    pub peer_id: PeerId,
}

/// Outbound DTO carrying the snapshot and the metadata callers must
/// echo back through `_meta`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadResourceOutcome {
    /// Shell PTY output buffer slice.
    Shell {
        /// Canonical URI (no `?cursor=`).
        uri: String,
        /// UTF-8 lossy slice of the rolling buffer.
        data: Bytes,
        /// New cursor value the peer should pass on the next read.
        cursor: u64,
        /// Cumulative buffer length at snapshot time.
        buffer_size: u64,
        /// Latest sequence number observed.
        last_seq: u64,
        /// Lifecycle hint string ("open" or "closed").
        status: String,
    },
    /// Async command output (interleaved stdout + stderr, v3-compatible).
    Command {
        /// Canonical URI.
        uri: String,
        /// Stdout bytes.
        stdout: Bytes,
        /// Stderr bytes.
        stderr: Bytes,
        /// Composite cursor over the combined payload.
        cursor: u64,
        /// Combined buffer length at snapshot time.
        buffer_size: u64,
        /// Latest sequence number observed.
        last_seq: u64,
        /// Lifecycle hint string.
        status: String,
    },
    /// Point-in-time SFTP transfer progress snapshot.
    Transfer {
        /// Canonical URI.
        uri: String,
        /// JSON-serialised payload (already rendered for transport).
        json_payload: String,
        /// Latest sequence number observed.
        last_seq: u64,
        /// Lifecycle hint string.
        status: String,
    },
    /// SSH session health snapshot.
    Session {
        /// Canonical URI.
        uri: String,
        /// JSON-serialised payload (already rendered for transport).
        json_payload: String,
        /// Latest sequence number observed.
        last_seq: u64,
        /// Lifecycle hint string ("healthy"/"unhealthy"/"unknown").
        status: String,
    },
    /// Port-forwarder event snapshot.
    ///
    /// Always present so the read dispatcher has a single outcome shape.
    /// Only produced when the `port_forward` feature is enabled; the
    /// disabled build rejects `forward://` reads with `FEATURE_DISABLED`
    /// before constructing this variant.
    Forward {
        /// Canonical URI.
        uri: String,
        /// JSON-serialised payload.
        json_payload: String,
        /// Latest sequence number observed.
        last_seq: u64,
        /// Lifecycle hint string.
        status: String,
    },
}

/// Read-resource use case. Sub-registers retain `Arc` handles to every
/// repository plus the [`OutputStreamPort`] and [`SubscriberRegistryPort`].
///
/// The forward repository is always present as a type parameter so the
/// [`crate::composition::UseCases`] container has a single shape across
/// both `port_forward` feature configurations. When the feature is
/// disabled the `forward://` dispatch arm short-circuits with
/// `FEATURE_DISABLED` before touching the (always-empty) repository.
#[derive(Debug)]
pub struct ReadResourceUseCase<ShR, CR, TR, SR, FR, OS, Sub>
where
    ShR: ShellRepository + Send + Sync,
    CR: CommandRepository + Send + Sync,
    TR: TransferRepository + Send + Sync,
    SR: SessionRepository + Send + Sync,
    FR: ForwardRepository + Send + Sync,
    OS: OutputStreamPort + Send + Sync,
    Sub: SubscriberRegistryPort,
{
    shells: Arc<ShR>,
    commands: Arc<CR>,
    transfers: Arc<TR>,
    sessions: Arc<SR>,
    forwards: Arc<FR>,
    output: Arc<OS>,
    subscribers: Arc<Sub>,
    max_read_bytes: usize,
}

impl<ShR, CR, TR, SR, FR, OS, Sub> ReadResourceUseCase<ShR, CR, TR, SR, FR, OS, Sub>
where
    ShR: ShellRepository + Send + Sync,
    CR: CommandRepository + Send + Sync,
    TR: TransferRepository + Send + Sync,
    SR: SessionRepository + Send + Sync,
    FR: ForwardRepository + Send + Sync,
    OS: OutputStreamPort + Send + Sync,
    Sub: SubscriberRegistryPort,
{
    /// Wire the use case from already-shared adapter handles.
    #[must_use]
    pub const fn new(
        shells: Arc<ShR>,
        commands: Arc<CR>,
        transfers: Arc<TR>,
        sessions: Arc<SR>,
        forwards: Arc<FR>,
        output: Arc<OS>,
        subscribers: Arc<Sub>,
    ) -> Self {
        Self {
            shells,
            commands,
            transfers,
            sessions,
            forwards,
            output,
            subscribers,
            max_read_bytes: DEFAULT_MAX_READ_BYTES,
        }
    }

    /// Override the per-read payload cap in bytes (`0` disables it).
    #[must_use]
    pub const fn with_max_read_bytes(mut self, max_read_bytes: usize) -> Self {
        self.max_read_bytes = max_read_bytes;
        self
    }

    /// Per-read payload cap in bytes (`0` disables it).
    #[must_use]
    pub const fn max_read_bytes(&self) -> usize {
        self.max_read_bytes
    }

    /// Dispatch a `forward://` read.
    ///
    /// With `port_forward` enabled this queries the forward repository;
    /// with the feature disabled it rejects the read with
    /// `FEATURE_DISABLED` (matching legacy behaviour) while keeping the
    /// always-present `forwards` field live via [`forward_read_disabled`].
    #[cfg_attr(
        not(feature = "port_forward"),
        expect(
            clippy::unused_async,
            reason = "async parity with the port_forward build, which awaits read_forward"
        )
    )]
    async fn dispatch_forward(
        &self,
        parsed: &ParsedUri,
        canonical: &str,
        peer_id: &PeerId,
    ) -> Result<ReadResourceOutcome, DomainError> {
        #[cfg(feature = "port_forward")]
        {
            read_forward(
                &*self.forwards,
                &*self.subscribers,
                parsed,
                canonical,
                peer_id,
                self.max_read_bytes,
            )
            .await
        }
        #[cfg(not(feature = "port_forward"))]
        {
            forward_read_disabled(&self.forwards, parsed, canonical, peer_id)
        }
    }

    /// Drive the read orchestration. See module-level docs.
    ///
    /// # Errors
    ///
    /// - [`DomainError::InvalidArgument`] when the URI fails to parse.
    /// - Resource-specific not-found errors when the URI does not
    ///   resolve to a live aggregate.
    #[allow(
        clippy::too_many_lines,
        reason = "five-arm dispatcher: each arm needs explicit port wiring; extracting helpers per arm hurts readability"
    )]
    pub async fn execute(
        &self,
        req: ReadResourceRequest,
    ) -> Result<ReadResourceOutcome, DomainError> {
        let parsed =
            parse_uri(&req.uri).map_err(|e| DomainError::InvalidArgument(e.to_string()))?;
        let canonical = canonical_uri(parsed.kind, &parsed.id);
        match parsed.kind {
            ResourceKind::Shell => {
                read_shell(
                    &*self.shells,
                    &*self.output,
                    &*self.subscribers,
                    &parsed,
                    &canonical,
                    &req.peer_id,
                    self.max_read_bytes,
                )
                .await
            }
            ResourceKind::Command => {
                read_command(
                    &*self.commands,
                    &*self.output,
                    &*self.subscribers,
                    &parsed,
                    &canonical,
                    &req.peer_id,
                    self.max_read_bytes,
                )
                .await
            }
            ResourceKind::Transfer => {
                read_transfer(&*self.transfers, &*self.subscribers, &parsed, &canonical).await
            }
            ResourceKind::Session => {
                read_session(&*self.sessions, &*self.subscribers, &parsed, &canonical).await
            }
            ResourceKind::Forward => {
                self.dispatch_forward(&parsed, &canonical, &req.peer_id)
                    .await
            }
            ResourceKind::Serial => Err(DomainError::InvalidArgument(
                "serial:// reads are dispatched at the MCP infra layer (see resource_handlers::read_serial); the application use case is bypassed for v5.2 — see ADR 0009"
                    .to_string(),
            )),
            ResourceKind::Rsync => Err(DomainError::InvalidArgument(
                "rsync:// reads are dispatched at the MCP infra layer (see resource_handlers); the application use case is bypassed — see ADR 0011"
                    .to_string(),
            )),
        }
    }
}

async fn read_shell<ShR, OS, Sub>(
    shells: &ShR,
    output: &OS,
    subscribers: &Sub,
    parsed: &ParsedUri,
    canonical: &str,
    peer_id: &PeerId,
    max_read_bytes: usize,
) -> Result<ReadResourceOutcome, DomainError>
where
    ShR: ShellRepository + Send + Sync,
    OS: OutputStreamPort + Send + Sync,
    Sub: SubscriberRegistryPort,
{
    let id = ShellId::new(parsed.id.clone());
    let entity = shells
        .get(&id)
        .await?
        .ok_or_else(|| DomainError::ShellNotFound(id.clone()))?;
    let buffer_len = output.shell_len(&id).await?;
    let start = resolve_start_offset(parsed.cursor, subscribers, peer_id, canonical, buffer_len);
    // One byte of lookahead tells `utf8_safe_end` whether the byte at the
    // cap is a continuation byte, so a split code point backs off cleanly.
    let fetch = lookahead(max_read_bytes);
    let snapshot = output.snapshot_shell_window(&id, start, fetch).await?;
    // The snapshot is the truth for both values: a concurrent wrap between
    // the length load and the window load must not let the cursor pass it.
    let buffer_size = snapshot.byte_cursor;
    let start = start.min(buffer_size);
    let end = capped_end(&snapshot.stdout, max_read_bytes);
    let data = snapshot.stdout.slice(..end);
    let cursor = start.saturating_add(u64_from_usize(data.len()));
    let _new_cursor = subscribers.advance_peer_byte_cursor(peer_id, canonical, cursor);
    let status = entity.status.to_string();
    Ok(ReadResourceOutcome::Shell {
        uri: canonical.to_string(),
        data,
        cursor,
        buffer_size,
        last_seq: snapshot.last_seq,
        status,
    })
}

async fn read_command<CR, OS, Sub>(
    commands: &CR,
    output: &OS,
    subscribers: &Sub,
    parsed: &ParsedUri,
    canonical: &str,
    peer_id: &PeerId,
    max_read_bytes: usize,
) -> Result<ReadResourceOutcome, DomainError>
where
    CR: CommandRepository + Send + Sync,
    OS: OutputStreamPort + Send + Sync,
    Sub: SubscriberRegistryPort,
{
    let id = CommandId::new(parsed.id.clone());
    let entity = commands
        .get(&id)
        .await?
        .ok_or_else(|| DomainError::CommandNotFound(id.clone()))?;
    let combined_len = output.command_len(&id).await?;
    let start = resolve_start_offset(parsed.cursor, subscribers, peer_id, canonical, combined_len);
    // Cursor advances over the concatenated stdout+stderr stream; the
    // window is served stdout first and carries one lookahead byte so the
    // UTF-8 back-off works on either stream boundary.
    let fetch = lookahead(max_read_bytes);
    let snapshot = output.snapshot_command_window(&id, start, fetch).await?;
    // Report the snapshot length, not the earlier load, so the cursor can
    // never exceed the buffer that actually served the bytes.
    let buffer_size = snapshot.byte_cursor;
    let start = start.min(buffer_size);
    let (stdout, stderr, delivered) =
        split_combined_window(&snapshot.stdout, &snapshot.stderr, 0, max_read_bytes);
    let cursor = start.saturating_add(delivered);
    let _new_cursor = subscribers.advance_peer_byte_cursor(peer_id, canonical, cursor);
    let status = entity.status.to_string();
    Ok(ReadResourceOutcome::Command {
        uri: canonical.to_string(),
        stdout,
        stderr,
        cursor,
        buffer_size,
        last_seq: snapshot.last_seq,
        status,
    })
}

/// End offset of the read window that starts at `start` over a buffer of
/// `len` bytes. `max == 0` disables the cap; otherwise the window stops at
/// `start + max`, clamped to the tail.
pub(crate) fn window_end(start: u64, len: u64, max: usize) -> u64 {
    if max == 0 {
        return len;
    }
    start.saturating_add(u64_from_usize(max)).min(len)
}

/// Back the proposed window end off a split UTF-8 code point.
///
/// Walks back at most three continuation bytes (the longest UTF-8
/// sequence is four bytes) while staying above `start`. The result may
/// equal `start` when the cap is shorter than one code point.
fn utf8_backoff_end(bytes: &[u8], start: usize, proposed: usize) -> usize {
    let proposed = proposed.min(bytes.len());
    let mut end = proposed;
    let mut steps = 0_u8;
    while end > start && end < bytes.len() && steps < 3 && (bytes[end] & 0b1100_0000) == 0b1000_0000
    {
        end -= 1;
        steps += 1;
    }
    end
}

/// Back the proposed window end off a split UTF-8 code point, forcing
/// forward progress.
///
/// When the walk reaches `start` — a cap shorter than one code point or
/// malformed bytes — the original `proposed` end is returned so a read
/// that has no other progress never stalls.
pub(crate) fn utf8_safe_end(bytes: &[u8], start: usize, proposed: usize) -> usize {
    let proposed = proposed.min(bytes.len());
    let end = utf8_backoff_end(bytes, start, proposed);
    if end == start { proposed } else { end }
}

/// Bytes to fetch past the cap so [`utf8_safe_end`] can inspect the byte
/// that follows the window (`0` when the cap is disabled).
const fn lookahead(max: usize) -> usize {
    if max == 0 { 0 } else { max.saturating_add(1) }
}

/// End offset of a window already fetched with [`lookahead`].
///
/// The extra byte, when present, lets [`utf8_safe_end`] back off a code
/// point split by the cap.
fn capped_end(bytes: &[u8], max: usize) -> usize {
    if max == 0 || bytes.len() <= max {
        return bytes.len();
    }
    utf8_safe_end(bytes, 0, max)
}

/// Slice `buffer` from `start` to the cap boundary, UTF-8 safe.
#[cfg(feature = "port_forward")]
fn window_slice(buffer: &[u8], start: u64, max: usize) -> &[u8] {
    let len = u64_from_usize(buffer.len());
    let start_usize = usize::try_from(start).unwrap_or(usize::MAX);
    let end_usize = usize::try_from(window_end(start, len, max)).unwrap_or(usize::MAX);
    let end_usize = utf8_safe_end(buffer, start_usize, end_usize);
    &buffer[start_usize..end_usize]
}

/// Slices the concatenated `stdout + stderr` command stream against a byte
/// offset `start` and a payload cap, returning the fresh tail of each buffer
/// plus the number of bytes delivered.
///
/// `stdout` is served first and `stderr` receives the remaining budget, so
/// the delivered total never exceeds `max` (`0` disables the cap). `start` is
/// clamped to the combined length so an out-of-range cursor yields
/// empty/empty rather than panicking.
pub(crate) fn split_combined_window(
    stdout: &Bytes,
    stderr: &Bytes,
    start: u64,
    max: usize,
) -> (Bytes, Bytes, u64) {
    let stdout_len = u64_from_usize(stdout.len());
    let stderr_len = u64_from_usize(stderr.len());
    let combined_len = stdout_len.saturating_add(stderr_len);
    let start = start.min(combined_len);
    let (stdout_start, stderr_start) = if start <= stdout_len {
        (usize::try_from(start).unwrap_or(usize::MAX), 0_usize)
    } else {
        (
            stdout.len(),
            usize::try_from(start - stdout_len).unwrap_or(usize::MAX),
        )
    };
    let stdout_proposed = usize::try_from(window_end(start, stdout_len, max)).unwrap_or(usize::MAX);
    let stdout_end = utf8_safe_end(stdout, stdout_start, stdout_proposed);
    let delivered_stdout = u64_from_usize(stdout_end - stdout_start);
    let stderr_end = if max == 0 {
        usize::try_from(stderr_len).unwrap_or(usize::MAX)
    } else {
        capped_stderr_end(stderr, delivered_stdout, stderr_start, max)
    };
    let delivered = delivered_stdout.saturating_add(u64_from_usize(stderr_end - stderr_start));
    (
        stdout.slice(stdout_start..stdout_end),
        stderr.slice(stderr_start..stderr_end),
        delivered,
    )
}

/// End offset of the `stderr` share of a command window after `stdout`
/// delivered `delivered_stdout` bytes.
///
/// When stdout already made progress, stderr may deliver nothing and let the
/// next read start at the whole code point; otherwise forward progress is
/// forced so a read never stalls.
fn capped_stderr_end(
    stderr: &Bytes,
    delivered_stdout: u64,
    stderr_start: usize,
    max: usize,
) -> usize {
    let remaining = u64_from_usize(max).saturating_sub(delivered_stdout);
    let proposed = stderr_start
        .saturating_add(usize::try_from(remaining).unwrap_or(usize::MAX))
        .min(stderr.len());
    let end = utf8_backoff_end(stderr, stderr_start, proposed);
    if delivered_stdout > 0 || end > stderr_start {
        end
    } else {
        proposed
    }
}

async fn read_transfer<TR, Sub>(
    transfers: &TR,
    subscribers: &Sub,
    parsed: &ParsedUri,
    canonical: &str,
) -> Result<ReadResourceOutcome, DomainError>
where
    TR: TransferRepository + Send + Sync,
    Sub: SubscriberRegistryPort,
{
    let id = TransferId::new(parsed.id.clone());
    let entity = transfers
        .get(&id)
        .await?
        .ok_or_else(|| DomainError::TransferNotFound(id.clone()))?;
    let last_seq = subscribers.current_seq(parsed.kind, &parsed.id);
    let payload = json!({
        "transfer_id": entity.id.as_str(),
        "session_id": entity.session_id.as_str(),
        "direction": entity.direction.to_string(),
        "local_path": entity.local_path,
        "remote_path": entity.remote_path,
        "started_at": entity.started_at,
        "status": entity.status.to_string(),
        "bytes_transferred": entity.bytes_transferred,
        "total_bytes": entity.total_bytes,
        "error": entity.error,
        "last_seq": last_seq,
    });
    Ok(ReadResourceOutcome::Transfer {
        uri: canonical.to_string(),
        json_payload: payload.to_string(),
        last_seq,
        status: entity.status.to_string(),
    })
}

async fn read_session<SR, Sub>(
    sessions: &SR,
    subscribers: &Sub,
    parsed: &ParsedUri,
    canonical: &str,
) -> Result<ReadResourceOutcome, DomainError>
where
    SR: SessionRepository + Send + Sync,
    Sub: SubscriberRegistryPort,
{
    let id = SessionId::new(parsed.id.clone());
    let entity = sessions
        .get(&id)
        .await?
        .ok_or_else(|| DomainError::SessionNotFound(id.clone()))?;
    let last_seq = subscribers.current_seq(parsed.kind, &parsed.id);
    let healthy_str = entity
        .healthy
        .map_or("unknown", |h| if h { "healthy" } else { "unhealthy" });
    let payload = json!({
        "session_id": entity.id.as_str(),
        "host": entity.address.host(),
        "port": entity.address.port(),
        "username": entity.username,
        "agent_id": entity.agent_id.as_ref().map(|a| a.as_str().to_string()),
        "healthy": entity.healthy,
        "last_health_check": entity.last_health_check,
        "connected_at": entity.connected_at,
        "compression_enabled": entity.compression_enabled,
        "last_seq": last_seq,
    });
    Ok(ReadResourceOutcome::Session {
        uri: canonical.to_string(),
        json_payload: payload.to_string(),
        last_seq,
        status: healthy_str.to_string(),
    })
}

#[cfg(feature = "port_forward")]
async fn read_forward<FR, Sub>(
    forwards: &FR,
    subscribers: &Sub,
    parsed: &ParsedUri,
    canonical: &str,
    peer_id: &PeerId,
    max_read_bytes: usize,
) -> Result<ReadResourceOutcome, DomainError>
where
    FR: ForwardRepository + Send + Sync,
    Sub: SubscriberRegistryPort,
{
    let id = ForwardId::new(parsed.id.clone());
    let entity = forwards
        .get(&id)
        .await?
        .ok_or_else(|| DomainError::ForwardNotFound(id.clone()))?;
    let last_seq = subscribers.current_seq(parsed.kind, &parsed.id);
    let (events, events_cursor, events_buffer_size) =
        forward_events_tail(subscribers, parsed, canonical, peer_id, max_read_bytes);
    let payload = json!({
        "forward_id": entity.id.as_str(),
        "session_id": entity.session_id.as_str(),
        "local_port": entity.local_port,
        "remote_host": entity.remote_host,
        "remote_port": entity.remote_port,
        "started_at": entity.started_at,
        "status": entity.status.to_string(),
        "last_seq": last_seq,
        "events": events,
        "events_cursor": events_cursor,
        "events_buffer_size": events_buffer_size,
    });
    Ok(ReadResourceOutcome::Forward {
        uri: canonical.to_string(),
        json_payload: payload.to_string(),
        last_seq,
        status: entity.status.to_string(),
    })
}

/// Slice the fresh event tail for a `forward://` resource read and advance
/// the per-peer byte cursor. Returns `(events, events_cursor,
/// events_buffer_size)`.
///
/// BUG #3 fix — `forward://` events are recorded only into the
/// subscription registry's tail accumulator (there is no dedicated
/// `OutputStreamPort` for lifecycle events), so this slices the same way
/// `read_shell` slices its PTY buffer: resolve the start offset from
/// `?cursor=`, take the fresh tail, then advance the per-peer cursor.
#[cfg(feature = "port_forward")]
fn forward_events_tail<Sub>(
    subscribers: &Sub,
    parsed: &ParsedUri,
    canonical: &str,
    peer_id: &PeerId,
    max_read_bytes: usize,
) -> (String, u64, u64)
where
    Sub: SubscriberRegistryPort,
{
    let tail = subscribers.tail_snapshot(parsed.kind, &parsed.id);
    let events_buffer_size = u64_from_usize(tail.len());
    let start = resolve_start_offset(
        parsed.cursor,
        subscribers,
        peer_id,
        canonical,
        events_buffer_size,
    );
    let slice = window_slice(&tail, start, max_read_bytes);
    let events_cursor = start.saturating_add(u64_from_usize(slice.len()));
    let _new_cursor = subscribers.advance_peer_byte_cursor(peer_id, canonical, events_cursor);
    let events = String::from_utf8_lossy(slice).into_owned();
    (events, events_cursor, events_buffer_size)
}

/// Reject a `forward://` read when the `port_forward` feature is disabled.
///
/// Consumes the always-present forward-repository handle (plus the parsed
/// URI / canonical form) by reference so the [`ReadResourceUseCase`]
/// `forwards` field and the dispatch parameters stay live in this build;
/// the repository is inert here. Reproduces the legacy `FEATURE_DISABLED`
/// rejection byte-for-byte.
#[cfg(not(feature = "port_forward"))]
fn forward_read_disabled<FR>(
    _forwards: &Arc<FR>,
    _parsed: &ParsedUri,
    _canonical: &str,
    _peer_id: &PeerId,
) -> Result<ReadResourceOutcome, DomainError>
where
    FR: ForwardRepository + Send + Sync,
{
    Err(DomainError::InvalidArgument(
        "FEATURE_DISABLED: forward:// resources require the port_forward Cargo feature".to_string(),
    ))
}

fn resolve_start_offset<Sub: SubscriberRegistryPort>(
    cursor: CursorMode,
    subscribers: &Sub,
    peer_id: &PeerId,
    canonical: &str,
    buffer_len: u64,
) -> u64 {
    match cursor {
        CursorMode::Snapshot => 0,
        CursorMode::Auto => subscribers
            .peer_byte_cursor(peer_id, canonical)
            .min(buffer_len),
        CursorMode::At(n) => n.min(buffer_len),
    }
}

fn u64_from_usize(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

#[cfg(test)]
#[allow(
    clippy::too_many_lines,
    reason = "exhaustive coverage of the dispatcher requires many small fixtures"
)]
mod tests {
    use super::{
        CursorMode, ParseError, ReadResourceOutcome, ReadResourceRequest, ReadResourceUseCase,
        canonical_uri, parse_uri, split_combined_window, u64_from_usize, utf8_safe_end, window_end,
    };
    use crate::adapters::repo::dashmap::command::DashMapCommandRepo;
    use crate::adapters::repo::dashmap::session::DashMapSessionRepo;
    use crate::adapters::repo::dashmap::shell::DashMapShellRepo;
    use crate::adapters::repo::dashmap::transfer::DashMapTransferRepo;
    use crate::domain::command::CommandEntity;
    use crate::domain::error::DomainError;
    use crate::domain::identity::Address;
    use crate::domain::ids::{CommandId, PeerId, SessionId, ShellId, TransferId};
    use crate::domain::session::SessionEntity;
    use crate::domain::shell::{ShellEntity, ShellTerminal};
    use crate::domain::transfer::{TransferDirection, TransferEntity};
    use crate::ports::command_repo::CommandRepository;
    use crate::ports::output_stream::{OutputSnapshot, OutputStreamPort};
    use crate::ports::session_repo::SessionRepository;
    use crate::ports::shell_repo::ShellRepository;
    use crate::ports::subscriber_registry::{
        ResourceKind, SubscriberRegistryPort, SubscriberSnapshot,
    };
    use crate::ports::transfer_repo::TransferRepository;
    use bytes::Bytes;
    use chrono::{TimeZone, Utc};
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;

    use crate::adapters::repo::dashmap::forward::DashMapForwardRepo;
    #[cfg(feature = "port_forward")]
    use crate::domain::forward::ForwardEntity;
    #[cfg(feature = "port_forward")]
    use crate::domain::ids::ForwardId;
    #[cfg(feature = "port_forward")]
    use crate::ports::forward_repo::ForwardRepository;

    #[derive(Debug, Default)]
    struct StubOutput {
        shell: Mutex<Option<OutputSnapshot>>,
        command: Mutex<Option<OutputSnapshot>>,
    }

    impl StubOutput {
        fn set_shell(&self, snap: OutputSnapshot) {
            if let Ok(mut g) = self.shell.lock() {
                *g = Some(snap);
            }
        }

        fn set_command(&self, snap: OutputSnapshot) {
            if let Ok(mut g) = self.command.lock() {
                *g = Some(snap);
            }
        }
    }

    impl OutputStreamPort for StubOutput {
        async fn snapshot_command(&self, id: &CommandId) -> Result<OutputSnapshot, DomainError> {
            self.command
                .lock()
                .ok()
                .and_then(|g| g.clone())
                .ok_or_else(|| DomainError::CommandNotFound(id.clone()))
        }

        async fn snapshot_shell(&self, id: &ShellId) -> Result<OutputSnapshot, DomainError> {
            self.shell
                .lock()
                .ok()
                .and_then(|g| g.clone())
                .ok_or_else(|| DomainError::ShellNotFound(id.clone()))
        }

        async fn shell_produced_total(&self, id: &ShellId) -> Result<u64, DomainError> {
            Ok(self.snapshot_shell(id).await?.byte_cursor)
        }
    }

    #[derive(Debug, Default)]
    struct StubRegistry {
        cursors: dashmap::DashMap<(PeerId, String), AtomicU64>,
        tails: dashmap::DashMap<(ResourceKind, String), Bytes>,
    }

    impl StubRegistry {
        fn set_tail(&self, kind: ResourceKind, id: &str, tail: Bytes) {
            self.tails.insert((kind, id.to_string()), tail);
        }
    }

    impl SubscriberRegistryPort for StubRegistry {
        fn next_seq(&self, _kind: ResourceKind, _id: &str) -> u64 {
            0
        }
        fn current_seq(&self, _kind: ResourceKind, _id: &str) -> u64 {
            7
        }
        fn poke(&self, _k: ResourceKind, _id: &str) {}
        fn compensate_truncation(&self, _uri: &str, _bytes: u64) {}
        fn snapshot_subscribers(&self, _uri: &str) -> Vec<SubscriberSnapshot> {
            Vec::new()
        }
        fn peer_byte_cursor(&self, peer_id: &PeerId, uri: &str) -> u64 {
            self.cursors
                .get(&(peer_id.clone(), uri.to_string()))
                .map_or(0, |entry| entry.load(Ordering::Relaxed))
        }
        fn advance_peer_byte_cursor(&self, peer_id: &PeerId, uri: &str, target: u64) -> u64 {
            let entry = self
                .cursors
                .entry((peer_id.clone(), uri.to_string()))
                .or_default();
            entry.fetch_max(target, Ordering::Relaxed);
            entry.load(Ordering::Relaxed)
        }
        fn gc_closed_peers(&self) -> usize {
            0
        }
        fn tail_snapshot(&self, kind: ResourceKind, resource_id: &str) -> Bytes {
            self.tails
                .get(&(kind, resource_id.to_string()))
                .map_or_else(Bytes::new, |entry| entry.value().clone())
        }
    }

    type UseCaseUnderTest = ReadResourceUseCase<
        DashMapShellRepo,
        DashMapCommandRepo,
        DashMapTransferRepo,
        DashMapSessionRepo,
        DashMapForwardRepo,
        StubOutput,
        StubRegistry,
    >;

    struct Harness {
        uc: UseCaseUnderTest,
        shells: Arc<DashMapShellRepo>,
        commands: Arc<DashMapCommandRepo>,
        transfers: Arc<DashMapTransferRepo>,
        sessions: Arc<DashMapSessionRepo>,
        #[cfg(feature = "port_forward")]
        forwards: Arc<DashMapForwardRepo>,
        output: Arc<StubOutput>,
        subscribers: Arc<StubRegistry>,
    }

    fn build_harness() -> Harness {
        let shells = Arc::new(DashMapShellRepo::new());
        let commands = Arc::new(DashMapCommandRepo::new());
        let transfers = Arc::new(DashMapTransferRepo::new());
        let sessions = Arc::new(DashMapSessionRepo::new());
        let forwards = Arc::new(DashMapForwardRepo::new());
        let output = Arc::new(StubOutput::default());
        let subscribers = Arc::new(StubRegistry::default());
        let uc = ReadResourceUseCase::new(
            Arc::clone(&shells),
            Arc::clone(&commands),
            Arc::clone(&transfers),
            Arc::clone(&sessions),
            Arc::clone(&forwards),
            Arc::clone(&output),
            Arc::clone(&subscribers),
        );
        Harness {
            uc,
            shells,
            commands,
            transfers,
            sessions,
            #[cfg(feature = "port_forward")]
            forwards,
            output,
            subscribers,
        }
    }

    fn sample_address() -> Address {
        Address::new("h.example.com".to_string(), 22).expect("address")
    }

    async fn seed_shell(repo: &DashMapShellRepo, id: &str, sid: &str) {
        repo.insert(ShellEntity::new(
            ShellId::new(id.to_string()),
            SessionId::new(sid.to_string()),
            ShellTerminal::new("xterm".to_string(), 80, 24),
            Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
            Duration::from_secs(60),
            10 * 1024 * 1024,
        ))
        .await
        .expect("seed shell");
    }

    async fn seed_command(repo: &DashMapCommandRepo, id: &str, sid: &str, cmd: &str) {
        repo.insert(CommandEntity::new(
            CommandId::new(id.to_string()),
            SessionId::new(sid.to_string()),
            cmd.to_string(),
            Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
        ))
        .await
        .expect("seed command");
    }

    async fn seed_transfer(repo: &DashMapTransferRepo, id: &str, sid: &str) {
        repo.insert(TransferEntity::new(
            TransferId::new(id.to_string()),
            SessionId::new(sid.to_string()),
            TransferDirection::Upload,
            "/tmp/x".to_string(),
            "/r/x".to_string(),
            Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
            1024,
        ))
        .await
        .expect("seed transfer");
    }

    async fn seed_session(repo: &DashMapSessionRepo, id: &str, healthy: Option<bool>) {
        repo.insert(SessionEntity {
            id: SessionId::new(id.to_string()),
            name: None,
            agent_id: None,
            address: sample_address(),
            username: "alice".to_string(),
            connected_at: Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
            default_timeout: Duration::from_secs(30),
            retry_attempts: 0,
            compression_enabled: true,
            last_health_check: None,
            healthy,
        })
        .await
        .expect("seed session");
    }

    #[cfg(feature = "port_forward")]
    async fn seed_forward(repo: &DashMapForwardRepo, id: &str, sid: &str) {
        repo.insert(ForwardEntity::new(
            ForwardId::new(id.to_string()),
            SessionId::new(sid.to_string()),
            8080,
            "internal".to_string(),
            80,
            Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
        ))
        .await
        .expect("seed forward");
    }

    fn req(uri: &str, peer: &str) -> ReadResourceRequest {
        ReadResourceRequest {
            uri: uri.to_string(),
            peer_id: PeerId::new(peer.to_string()),
        }
    }

    // ---- parser tests --------------------------------------------------

    #[test]
    fn parse_uri_supports_every_scheme() {
        for kind in [
            ResourceKind::Shell,
            ResourceKind::Command,
            ResourceKind::Transfer,
            ResourceKind::Session,
            ResourceKind::Forward,
            ResourceKind::Serial,
            ResourceKind::Rsync,
        ] {
            let uri = canonical_uri(kind, "abc");
            let parsed = parse_uri(&uri).expect("parse");
            assert_eq!(parsed.kind, kind);
            assert_eq!(parsed.id, "abc");
            assert_eq!(parsed.cursor, CursorMode::Snapshot);
        }
    }

    #[test]
    fn parse_uri_rejects_unsafe_id_charset() {
        for bad in [
            "shell://id with spaces/output",
            "command://nonexistent_with_unicode_😀_/output",
            "shell://id\nnewline/output",
            "command://id'quote/output",
            "shell://id;semicolon/output",
            "command://id..dotdot/output",
        ] {
            let err = parse_uri(bad).expect_err("must error");
            assert!(
                matches!(err, ParseError::BadIdCharset(_)),
                "expected BadIdCharset for {bad:?}, got {err:?}"
            );
        }
    }

    #[test]
    fn parse_uri_accepts_uuidv7_and_legacy_id_charsets() {
        // UUIDv7-style id (lowercase hex + dashes).
        let parsed =
            parse_uri("shell://01902e76-9f1a-7c3d-bd9b-f5a30c7df0ab/output").expect("parse uuidv7");
        assert_eq!(parsed.id, "01902e76-9f1a-7c3d-bd9b-f5a30c7df0ab");
        // Legacy snake-case + numeric id.
        let parsed = parse_uri("command://cmd_42-abc/output").expect("parse legacy");
        assert_eq!(parsed.id, "cmd_42-abc");
    }

    #[test]
    fn parse_uri_rejects_bad_scheme_with_diagnostic() {
        let err = parse_uri("ftp://x/output").expect_err("must error");
        match err {
            ParseError::BadScheme(scheme) => assert_eq!(scheme, "ftp"),
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn parse_uri_rejects_missing_id() {
        assert!(matches!(
            parse_uri("shell:///output"),
            Err(ParseError::MissingId)
        ));
    }

    #[test]
    fn parse_uri_rejects_bad_subpath() {
        let err = parse_uri("shell://abc/progress").expect_err("must error");
        match err {
            ParseError::BadSubPath { expected, got } => {
                assert_eq!(expected, "output");
                assert_eq!(got, "progress");
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn parse_uri_rejects_bad_cursor() {
        let err = parse_uri("shell://abc/output?cursor=banana").expect_err("must error");
        match err {
            ParseError::BadCursor(value) => assert_eq!(value, "banana"),
            other => panic!("unexpected: {other:?}"),
        }
    }

    // ---- happy-path dispatcher ----------------------------------------

    #[tokio::test(flavor = "multi_thread")]
    async fn read_shell_returns_buffer_slice_and_advances_cursor() {
        let h = build_harness();
        seed_shell(&h.shells, "sh-1", "s-1").await;
        h.output.set_shell(OutputSnapshot {
            byte_cursor: 0,
            last_seq: 3,
            stdout: Bytes::from_static(b"hello world"),
            stderr: Bytes::new(),
        });
        let outcome =
            h.uc.execute(req("shell://sh-1/output", "peer-1"))
                .await
                .expect("execute");
        match outcome {
            ReadResourceOutcome::Shell {
                uri,
                data,
                cursor,
                buffer_size,
                last_seq,
                status,
            } => {
                assert_eq!(uri, "shell://sh-1/output");
                assert_eq!(data.as_ref(), b"hello world");
                assert_eq!(cursor, 11);
                assert_eq!(buffer_size, 11);
                assert_eq!(last_seq, 3);
                assert_eq!(status, "open");
            }
            other => panic!("expected Shell, got {other:?}"),
        }
        // Cursor was bumped to 11 in the registry.
        assert_eq!(
            h.subscribers
                .peer_byte_cursor(&PeerId::new("peer-1".to_string()), "shell://sh-1/output"),
            11
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn read_shell_with_auto_cursor_returns_only_fresh_bytes() {
        let h = build_harness();
        seed_shell(&h.shells, "sh-1", "s-1").await;
        h.output.set_shell(OutputSnapshot {
            byte_cursor: 0,
            last_seq: 1,
            stdout: Bytes::from_static(b"hello world"),
            stderr: Bytes::new(),
        });
        // First read consumes everything and bumps cursor to 11.
        let _ =
            h.uc.execute(req("shell://sh-1/output?cursor=auto", "peer-1"))
                .await
                .expect("first");
        // Producer adds " more" -> total 16 bytes.
        h.output.set_shell(OutputSnapshot {
            byte_cursor: 0,
            last_seq: 2,
            stdout: Bytes::from_static(b"hello world more"),
            stderr: Bytes::new(),
        });
        let outcome =
            h.uc.execute(req("shell://sh-1/output?cursor=auto", "peer-1"))
                .await
                .expect("second");
        match outcome {
            ReadResourceOutcome::Shell { data, cursor, .. } => {
                assert_eq!(data.as_ref(), b" more");
                assert_eq!(cursor, 16);
            }
            other => panic!("expected Shell, got {other:?}"),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn read_shell_with_explicit_cursor_overrides_registry_state() {
        let h = build_harness();
        seed_shell(&h.shells, "sh-1", "s-1").await;
        h.output.set_shell(OutputSnapshot {
            byte_cursor: 0,
            last_seq: 1,
            stdout: Bytes::from_static(b"hello world"),
            stderr: Bytes::new(),
        });
        let outcome =
            h.uc.execute(req("shell://sh-1/output?cursor=6", "peer-1"))
                .await
                .expect("execute");
        match outcome {
            ReadResourceOutcome::Shell { data, cursor, .. } => {
                assert_eq!(data.as_ref(), b"world");
                assert_eq!(cursor, 11);
            }
            other => panic!("expected Shell, got {other:?}"),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn read_shell_unknown_id_returns_shell_not_found() {
        let h = build_harness();
        let err =
            h.uc.execute(req("shell://ghost/output", "peer-1"))
                .await
                .expect_err("must fail");
        match err {
            DomainError::ShellNotFound(id) => assert_eq!(id.as_str(), "ghost"),
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn read_command_concatenates_stdout_and_stderr_lengths() {
        let h = build_harness();
        seed_command(&h.commands, "c-1", "s-1", "echo hi").await;
        h.output.set_command(OutputSnapshot {
            byte_cursor: 0,
            last_seq: 5,
            stdout: Bytes::from_static(b"hi"),
            stderr: Bytes::from_static(b"err"),
        });
        let outcome =
            h.uc.execute(req("command://c-1/output", "peer-1"))
                .await
                .expect("execute");
        match outcome {
            ReadResourceOutcome::Command {
                stdout,
                stderr,
                buffer_size,
                cursor,
                last_seq,
                ..
            } => {
                assert_eq!(stdout.as_ref(), b"hi");
                assert_eq!(stderr.as_ref(), b"err");
                assert_eq!(buffer_size, 5);
                assert_eq!(cursor, 5);
                assert_eq!(last_seq, 5);
            }
            other => panic!("expected Command, got {other:?}"),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn read_command_second_auto_poll_with_no_new_bytes_returns_empty() {
        let h = build_harness();
        seed_command(&h.commands, "c-1", "s-1", "echo hi").await;
        h.output.set_command(OutputSnapshot {
            byte_cursor: 0,
            last_seq: 5,
            stdout: Bytes::from_static(b"hi"),
            stderr: Bytes::from_static(b"err"),
        });
        // First poll consumes everything and bumps the cursor to the combined length.
        let _ =
            h.uc.execute(req("command://c-1/output?cursor=auto", "peer-1"))
                .await
                .expect("first");
        // No producer activity between polls -> snapshot is unchanged.
        let outcome =
            h.uc.execute(req("command://c-1/output?cursor=auto", "peer-1"))
                .await
                .expect("second");
        match outcome {
            ReadResourceOutcome::Command {
                stdout,
                stderr,
                cursor,
                ..
            } => {
                assert_eq!(stdout.as_ref(), b"");
                assert_eq!(stderr.as_ref(), b"");
                assert_eq!(cursor, 5);
            }
            other => panic!("expected Command, got {other:?}"),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn read_command_cursor_landing_inside_stderr_slices_only_remaining_stderr() {
        let h = build_harness();
        seed_command(&h.commands, "c-1", "s-1", "echo hi").await;
        h.output.set_command(OutputSnapshot {
            byte_cursor: 0,
            last_seq: 7,
            stdout: Bytes::from_static(b"hi"),
            stderr: Bytes::from_static(b"error!"),
        });
        // Explicit cursor=3 lands one byte into stderr (stdout_len == 2).
        let outcome =
            h.uc.execute(req("command://c-1/output?cursor=3", "peer-1"))
                .await
                .expect("execute");
        match outcome {
            ReadResourceOutcome::Command {
                stdout,
                stderr,
                cursor,
                buffer_size,
                ..
            } => {
                assert_eq!(stdout.as_ref(), b"");
                assert_eq!(stderr.as_ref(), b"rror!");
                assert_eq!(buffer_size, 8);
                assert_eq!(cursor, 8);
            }
            other => panic!("expected Command, got {other:?}"),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn read_command_unknown_id_returns_command_not_found() {
        let h = build_harness();
        let err =
            h.uc.execute(req("command://ghost/output", "peer-1"))
                .await
                .expect_err("must fail");
        match err {
            DomainError::CommandNotFound(id) => assert_eq!(id.as_str(), "ghost"),
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn read_transfer_renders_json_payload() {
        let h = build_harness();
        seed_transfer(&h.transfers, "t-1", "s-1").await;
        let outcome =
            h.uc.execute(req("transfer://t-1/progress", "peer-1"))
                .await
                .expect("execute");
        match outcome {
            ReadResourceOutcome::Transfer {
                json_payload,
                last_seq,
                status,
                ..
            } => {
                assert!(json_payload.contains("t-1"));
                assert!(json_payload.contains("upload"));
                assert_eq!(last_seq, 7);
                assert_eq!(status, "running");
            }
            other => panic!("expected Transfer, got {other:?}"),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn read_transfer_unknown_id_returns_transfer_not_found() {
        let h = build_harness();
        let err =
            h.uc.execute(req("transfer://ghost/progress", "peer-1"))
                .await
                .expect_err("must fail");
        match err {
            DomainError::TransferNotFound(id) => assert_eq!(id.as_str(), "ghost"),
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn read_session_renders_json_payload_with_health_status() {
        let h = build_harness();
        seed_session(&h.sessions, "s-1", Some(true)).await;
        let outcome =
            h.uc.execute(req("session://s-1/health", "peer-1"))
                .await
                .expect("execute");
        match outcome {
            ReadResourceOutcome::Session {
                json_payload,
                status,
                ..
            } => {
                assert!(json_payload.contains("s-1"));
                assert!(json_payload.contains("alice"));
                assert_eq!(status, "healthy");
            }
            other => panic!("expected Session, got {other:?}"),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn read_session_never_probed_renders_unknown_status() {
        let h = build_harness();
        seed_session(&h.sessions, "fresh", None).await;
        let outcome =
            h.uc.execute(req("session://fresh/health", "peer-1"))
                .await
                .expect("execute");
        match outcome {
            ReadResourceOutcome::Session { status, .. } => assert_eq!(status, "unknown"),
            other => panic!("expected Session, got {other:?}"),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn read_session_unknown_id_returns_session_not_found() {
        let h = build_harness();
        let err =
            h.uc.execute(req("session://ghost/health", "peer-1"))
                .await
                .expect_err("must fail");
        match err {
            DomainError::SessionNotFound(id) => assert_eq!(id.as_str(), "ghost"),
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[cfg(feature = "port_forward")]
    #[tokio::test(flavor = "multi_thread")]
    async fn read_forward_renders_json_payload() {
        let h = build_harness();
        seed_forward(&h.forwards, "f-1", "s-1").await;
        let outcome =
            h.uc.execute(req("forward://f-1/events", "peer-1"))
                .await
                .expect("execute");
        match outcome {
            ReadResourceOutcome::Forward {
                json_payload,
                status,
                ..
            } => {
                assert!(json_payload.contains("f-1"));
                assert!(json_payload.contains("8080"));
                assert_eq!(status, "running");
            }
            other => panic!("expected Forward, got {other:?}"),
        }
    }

    #[cfg(feature = "port_forward")]
    #[tokio::test(flavor = "multi_thread")]
    async fn read_forward_unknown_id_returns_forward_not_found() {
        let h = build_harness();
        let err =
            h.uc.execute(req("forward://ghost/events", "peer-1"))
                .await
                .expect_err("must fail");
        match err {
            DomainError::ForwardNotFound(id) => assert_eq!(id.as_str(), "ghost"),
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn malformed_uri_returns_invalid_argument() {
        let h = build_harness();
        let err =
            h.uc.execute(req("ftp://x/output", "peer-1"))
                .await
                .expect_err("must fail");
        match err {
            DomainError::InvalidArgument(msg) => assert!(msg.contains("ftp")),
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn shell_cursor_advance_persists_across_consecutive_reads() {
        let h = build_harness();
        seed_shell(&h.shells, "sh-1", "s-1").await;
        h.output.set_shell(OutputSnapshot {
            byte_cursor: 0,
            last_seq: 1,
            stdout: Bytes::from_static(b"abcdef"),
            stderr: Bytes::new(),
        });
        let _ =
            h.uc.execute(req("shell://sh-1/output?cursor=auto", "peer-1"))
                .await
                .expect("first");
        // Same buffer, no producer activity. Auto cursor must yield empty.
        let outcome =
            h.uc.execute(req("shell://sh-1/output?cursor=auto", "peer-1"))
                .await
                .expect("second");
        match outcome {
            ReadResourceOutcome::Shell { data, .. } => assert!(data.is_empty()),
            other => panic!("expected Shell, got {other:?}"),
        }
    }

    // ---- window helpers ------------------------------------------------

    #[test]
    fn window_end_zero_max_returns_the_whole_tail() {
        assert_eq!(window_end(3, 10, 0), 10);
        assert_eq!(window_end(10, 10, 0), 10);
    }

    #[test]
    fn window_end_past_the_tail_clamps_to_the_tail() {
        assert_eq!(window_end(0, 10, 5), 5);
        assert_eq!(window_end(8, 10, 5), 10);
        assert_eq!(window_end(10, 10, 5), 10);
    }

    #[test]
    fn window_end_exact_boundary_is_the_boundary() {
        assert_eq!(window_end(0, 10, 10), 10);
        assert_eq!(window_end(5, 10, 5), 10);
    }

    #[test]
    fn utf8_safe_end_backs_off_a_split_code_point() {
        let bytes = "a😀b".as_bytes();
        // Indices 1..5 are the four bytes of the code point.
        assert_eq!(utf8_safe_end(bytes, 0, 3), 1);
        assert_eq!(utf8_safe_end(bytes, 0, 4), 1);
        assert_eq!(utf8_safe_end(bytes, 0, 5), 5);
        assert_eq!(utf8_safe_end(bytes, 0, bytes.len()), bytes.len());
    }

    #[test]
    fn utf8_safe_end_keeps_progress_on_a_tiny_window() {
        let bytes = [0b1000_0000_u8; 5];
        assert_eq!(utf8_safe_end(&bytes, 0, 1), 1);
        assert_eq!(utf8_safe_end(&bytes, 0, 0), 0);
    }

    #[test]
    fn split_combined_window_serves_stdout_first() {
        let stdout = Bytes::from_static(b"abcd");
        let stderr = Bytes::from_static(b"efgh");
        let (out, err, delivered) = split_combined_window(&stdout, &stderr, 0, 6);
        assert_eq!(out.as_ref(), b"abcd");
        assert_eq!(err.as_ref(), b"ef");
        assert_eq!(delivered, 6);
    }

    #[test]
    fn split_combined_window_zero_max_serves_everything() {
        let stdout = Bytes::from_static(b"abcd");
        let stderr = Bytes::from_static(b"efgh");
        let (out, err, delivered) = split_combined_window(&stdout, &stderr, 0, 0);
        assert_eq!(out.as_ref(), b"abcd");
        assert_eq!(err.as_ref(), b"efgh");
        assert_eq!(delivered, 8);
    }

    #[test]
    fn command_cap_between_stdout_and_multibyte_stderr_does_not_split_utf8() {
        let stdout = Bytes::from_static(b"0123456789");
        let stderr = Bytes::from("éé");
        let mut collected = Vec::new();
        let mut start = 0_u64;
        loop {
            let (out, err, delivered) = split_combined_window(&stdout, &stderr, start, 11);
            assert_eq!(delivered, u64_from_usize(out.len() + err.len()));
            collected.extend_from_slice(&out);
            collected.extend_from_slice(&err);
            if delivered == 0 {
                break;
            }
            start = start.saturating_add(delivered);
        }
        assert_eq!(start, u64_from_usize(stdout.len() + stderr.len()));
        assert_eq!(collected, "0123456789éé".as_bytes());
        assert!(std::str::from_utf8(&collected).is_ok());
    }

    // ---- per-read cap --------------------------------------------------

    #[test]
    fn read_shell_is_capped_per_call_sync() {
        read_shell_is_capped_per_call();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn read_shell_is_capped_per_call() {
        let mut h = build_harness();
        h.uc = h.uc.with_max_read_bytes(10);
        seed_shell(&h.shells, "sh-cap", "s-1").await;
        h.output.set_shell(OutputSnapshot {
            byte_cursor: 0,
            last_seq: 1,
            stdout: Bytes::from_static(&[b'a'; 100]),
            stderr: Bytes::new(),
        });
        let outcome =
            h.uc.execute(req("shell://sh-cap/output", "peer-cap"))
                .await
                .expect("execute");
        match outcome {
            ReadResourceOutcome::Shell {
                data,
                cursor,
                buffer_size,
                ..
            } => {
                assert_eq!(data.len(), 10);
                assert_eq!(cursor, 10);
                assert_eq!(buffer_size, 100);
            }
            other => panic!("expected Shell, got {other:?}"),
        }
        assert_eq!(
            h.subscribers.peer_byte_cursor(
                &PeerId::new("peer-cap".to_string()),
                "shell://sh-cap/output"
            ),
            10
        );
    }

    #[test]
    fn read_command_is_capped_per_call_sync() {
        read_command_is_capped_per_call();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn read_command_is_capped_per_call() {
        let mut h = build_harness();
        h.uc = h.uc.with_max_read_bytes(12);
        seed_command(&h.commands, "c-cap", "s-1", "echo hi").await;
        h.output.set_command(OutputSnapshot {
            byte_cursor: 0,
            last_seq: 2,
            stdout: Bytes::from_static(&[b'a'; 10]),
            stderr: Bytes::from_static(&[b'b'; 10]),
        });
        let outcome =
            h.uc.execute(req("command://c-cap/output", "peer-cap"))
                .await
                .expect("execute");
        match outcome {
            ReadResourceOutcome::Command {
                stdout,
                stderr,
                cursor,
                buffer_size,
                ..
            } => {
                assert_eq!(stdout.len(), 10);
                assert_eq!(stderr.len(), 2);
                assert_eq!(cursor, 12);
                assert_eq!(buffer_size, 20);
            }
            other => panic!("expected Command, got {other:?}"),
        }
    }

    #[test]
    fn read_forward_is_capped_per_call_sync() {
        read_forward_is_capped_per_call();
    }

    #[cfg(feature = "port_forward")]
    #[tokio::test(flavor = "multi_thread")]
    async fn read_forward_is_capped_per_call() {
        let mut h = build_harness();
        h.uc = h.uc.with_max_read_bytes(10);
        seed_forward(&h.forwards, "f-cap", "s-1").await;
        h.subscribers.set_tail(
            ResourceKind::Forward,
            "f-cap",
            Bytes::from_static(b"0123456789abcdefghij"),
        );
        let outcome =
            h.uc.execute(req("forward://f-cap/events", "peer-cap"))
                .await
                .expect("execute");
        match outcome {
            ReadResourceOutcome::Forward { json_payload, .. } => {
                assert!(json_payload.contains("\"events_cursor\":10"));
                assert!(json_payload.contains("\"events_buffer_size\":20"));
                assert!(json_payload.contains("0123456789"));
                assert!(!json_payload.contains("0123456789a"));
            }
            other => panic!("expected Forward, got {other:?}"),
        }
        assert_eq!(
            h.subscribers.peer_byte_cursor(
                &PeerId::new("peer-cap".to_string()),
                "forward://f-cap/events"
            ),
            10
        );
    }

    #[test]
    fn auto_cursor_paginates_without_skip_or_freeze_sync() {
        auto_cursor_paginates_without_skip_or_freeze();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn auto_cursor_paginates_without_skip_or_freeze() {
        let mut h = build_harness();
        h.uc = h.uc.with_max_read_bytes(8);
        seed_shell(&h.shells, "sh-page", "s-1").await;
        h.output.set_shell(OutputSnapshot {
            byte_cursor: 0,
            last_seq: 1,
            stdout: Bytes::from_static(b"abcdefghijklmnopqrstuvwx"),
            stderr: Bytes::new(),
        });
        let mut collected = Vec::new();
        let mut last_cursor = 0;
        loop {
            let outcome =
                h.uc.execute(req("shell://sh-page/output?cursor=auto", "peer-page"))
                    .await
                    .expect("read");
            match outcome {
                ReadResourceOutcome::Shell {
                    data,
                    cursor,
                    buffer_size,
                    ..
                } => {
                    assert!(cursor >= last_cursor, "cursor went backwards");
                    assert_eq!(buffer_size, 24, "buffer_size must stay the full length");
                    last_cursor = cursor;
                    if data.is_empty() {
                        break;
                    }
                    assert!(data.len() <= 8);
                    collected.extend_from_slice(&data);
                }
                other => panic!("expected Shell, got {other:?}"),
            }
        }
        assert_eq!(collected, b"abcdefghijklmnopqrstuvwx");
        assert_eq!(last_cursor, 24);
    }

    #[test]
    fn cap_boundary_is_utf8_safe_sync() {
        cap_boundary_is_utf8_safe();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn cap_boundary_is_utf8_safe() {
        let mut h = build_harness();
        h.uc = h.uc.with_max_read_bytes(6);
        seed_shell(&h.shells, "sh-utf8", "s-1").await;
        let full = "abcd😀ef".as_bytes().to_vec();
        h.output.set_shell(OutputSnapshot {
            byte_cursor: 0,
            last_seq: 1,
            stdout: Bytes::from(full.clone()),
            stderr: Bytes::new(),
        });
        let mut collected = Vec::new();
        loop {
            let outcome =
                h.uc.execute(req("shell://sh-utf8/output?cursor=auto", "peer-utf8"))
                    .await
                    .expect("read");
            match outcome {
                ReadResourceOutcome::Shell { data, .. } => {
                    if data.is_empty() {
                        break;
                    }
                    collected.extend_from_slice(&data);
                }
                other => panic!("expected Shell, got {other:?}"),
            }
        }
        assert_eq!(collected, full);
        assert!(std::str::from_utf8(&collected).is_ok());
    }
}
