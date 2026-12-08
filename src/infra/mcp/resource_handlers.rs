//! Resource handlers for the v4 inbound MCP layer.
//!
//! These functions adapt rmcp `resources/*` payloads onto the matching
//! `crate::application::*_resource` use cases. H16 keeps the rendering
//! deliberately minimal — H17 fills v3 parity (`_meta` cursors,
//! status keys, JSON payloads, etc.). The signatures are async so the
//! `ServerHandler` impl can call them straight from the rmcp dispatch
//! without intermediate wrappers.
//!
//! All handlers delegate to use cases living on the shared
//! [`crate::composition::UseCases`] container — they never reach into the
//! v3 storage globals.

use crate::adapters::lifecycle::leak_risk::LeakRiskAlert;
use crate::adapters::lifecycle::leak_risk::LeakWatcherProbe;
use crate::adapters::lifecycle::leak_risk::alert_canonical_uri;
use crate::adapters::lifecycle::leak_risk_severity::LeakRiskSeverity;
use crate::adapters::serial::state::SERIAL_REGISTRY;
use crate::adapters::serial::state::SerialPortState;
use crate::adapters::serial::state::advance_peer_cursor;
use crate::adapters::serial::state::peer_cursor;
use crate::adapters::serial::state::read_history_window;
use crate::application::cursor_mode::CursorMode;
use crate::application::list_resources::ListResourcesUseCase;
use crate::application::list_resources_request::ListResourcesRequest;
use crate::application::read_resource::ReadResourceUseCase;
use crate::application::read_resource::canonical_uri;
use crate::application::read_resource::parse_uri;
use crate::application::read_resource::utf8_safe_end;
use crate::application::read_resource::window_end;
use crate::application::read_resource_outcome::ReadResourceOutcome;
use crate::application::read_resource_request::ReadResourceRequest;
use crate::application::resource_listing::ResourceListing;
use crate::application::rsync_stats_snapshot::RsyncStatsSnapshot;
use crate::application::rsync_sync::RsyncSyncUseCase;
use crate::application::subscribe_resource::SubscribeResourceUseCase;
use crate::application::subscribe_resource_request::SubscribeResourceRequest;
use crate::application::unsubscribe_resource::UnsubscribeResourceUseCase;
use crate::application::unsubscribe_resource_request::UnsubscribeResourceRequest;
use crate::domain::error::DomainError;
use crate::domain::ids::SessionId;
use crate::domain::peer_id::PeerId;
use crate::domain::rsync_ids::RsyncId;
use crate::domain::rsync_status::RsyncStatus;
use crate::domain::serial_id::SerialId;
use crate::infra::mcp::helpers::nonce::generate_nonce;
use crate::infra::mcp::helpers::output::render_output_block;
use crate::infra::mcp::peer_handle::{PeerTable, RmcpPeerHandle};
use crate::ports::command_repo::CommandRepository;
use crate::ports::config::ConfigPort;
use crate::ports::forward_repo::ForwardRepository;
use crate::ports::id_generator::IdGeneratorPort;
use crate::ports::local_subscriber_registry_async::SubscriberRegistryAsync;
use crate::ports::notifier::PeerHandle;
use crate::ports::output_stream::OutputStreamPort;
use crate::ports::resource_kind::ResourceKind;
use crate::ports::rsync_repo::RsyncRepository;
use crate::ports::rsync_sftp_fs::RsyncSftpFsPort;
use crate::ports::rsync_transport::RsyncTransportPort;
use crate::ports::session_repo::SessionRepository;
use crate::ports::shell_repo::ShellRepository;
use crate::ports::ssh_client::SshClientPort;
use crate::ports::subscriber_registry::SubscriberRegistryPort;
use crate::ports::transfer_repo::TransferRepository;
use bytes::Bytes;
use rmcp::ErrorData as McpError;
use rmcp::RoleServer;
use rmcp::model::ListResourcesResult;
use rmcp::model::{
    MetaObject, ReadResourceRequestParams, ReadResourceResult, Resource, ResourceContents,
    SubscribeRequestParams, UnsubscribeRequestParams,
};
use rmcp::service::RequestContext;
use serde_json::{Map as JsonMap, Value as JsonValue};
use std::sync::Arc;

/// Map a [`DomainError`] onto an [`McpError`] for resource handlers.
///
/// The mapping mirrors v3 conventions: validation / parse errors
/// become `invalid_params`, not-found errors become
/// `resource_not_found`, everything else becomes `internal_error`.
fn map_resource_error(err: &DomainError) -> McpError {
    let message = err.to_string();
    match resource_error_category(err) {
        ResourceErrorCategory::InvalidParams => McpError::invalid_params(message, None),
        ResourceErrorCategory::NotFound => McpError::resource_not_found(message, None),
        ResourceErrorCategory::Internal => McpError::internal_error(message, None),
    }
}

/// Classify a [`DomainError`] for resource-handler rendering.
///
/// Split out of [`map_resource_error`] so the dispatcher stays under
/// the 30-line clippy threshold while keeping every variant under
/// compile-time scrutiny.
enum ResourceErrorCategory {
    InvalidParams,
    NotFound,
    Internal,
}

#[allow(
    clippy::too_many_lines,
    reason = "exhaustive DomainError match — pre-existing, unchanged by lane-bridge plumbing"
)]
const fn resource_error_category(err: &DomainError) -> ResourceErrorCategory {
    match err {
        DomainError::InvalidArgument(_)
        | DomainError::InvalidLagPolicy(_)
        | DomainError::InvalidLifetime(_) => ResourceErrorCategory::InvalidParams,
        // `ResourceGone` folds in here so the wire mapping stays consistent
        // with the `*NotFound` variants.
        DomainError::SessionNotFound(_)
        | DomainError::ShellNotFound(_)
        | DomainError::CommandNotFound(_)
        | DomainError::TransferNotFound(_)
        | DomainError::ForwardNotFound(_)
        | DomainError::ForwardPortNotFound(_)
        | DomainError::SerialNotFound(_)
        | DomainError::ResourceGone(_)
        | DomainError::SubNotFound(_)
        // ADR 0011 — rsync transport "not found" maps onto the
        // resource-NOT_FOUND class (the rsync binary is the missing
        // resource; same wire shape as `SESSION_NOT_FOUND`).
        | DomainError::RsyncNotFound(_) => ResourceErrorCategory::NotFound,
        DomainError::Auth(_)
        | DomainError::ConnectFailed(_)
        | DomainError::Transport(_)
        | DomainError::Timeout(_)
        | DomainError::Storage(_)
        | DomainError::Sftp(_)
        | DomainError::Serial(_)
        | DomainError::PortInUse(_)
        | DomainError::Internal(_)
        | DomainError::MaxCommandsExceeded { .. }
        | DomainError::MaxShellsExceeded { .. }
        | DomainError::MaxTransfersExceeded { .. }
        | DomainError::LifecycleStateConflict { .. }
        | DomainError::SessionRefcountUnderflow(_)
        | DomainError::MaxSubsPerUriExceeded { .. }
        | DomainError::MaxSubsTotalExceeded { .. }
        | DomainError::LaneBufferFull { .. }
        | DomainError::LagDetected { .. }
        | DomainError::MuxBackpressure
        | DomainError::RsyncVersionTooOld(_)
        | DomainError::RsyncProtocolError(_)
        | DomainError::RsyncFileListTooLarge { .. }
        | DomainError::RsyncPartialTransfer(_)
        | DomainError::SftpFeatureMissing(_)
        // ADR 0012 phase 10 — port-boundary oversize guard; mapped
        // onto the `Internal` resource category for the resource read
        // path (resources/read never produces this error today; the
        // mapping exists for exhaustiveness only).
        | DomainError::InlinePushOversize { .. } => ResourceErrorCategory::Internal,
    }
}

/// Handle `resources/list` for the v4 server.
///
/// # Errors
///
/// Propagates any port-level error from the underlying use case via
/// [`map_resource_error`].
pub async fn list_resources_impl<SR, CR, ShR, TR, FR>(
    use_case: &ListResourcesUseCase<SR, CR, ShR, TR, FR>,
    leak_probe: Option<&Arc<dyn LeakWatcherProbe>>,
) -> Result<ListResourcesResult, McpError>
where
    SR: SessionRepository + Send + Sync,
    CR: CommandRepository + Send + Sync,
    ShR: ShellRepository + Send + Sync,
    TR: TransferRepository + Send + Sync,
    FR: ForwardRepository + Send + Sync,
{
    let outcome = use_case
        .execute(ListResourcesRequest)
        .await
        .map_err(|e| map_resource_error(&e))?;
    Ok(attach_leak_warnings(
        ListResourcesResult::with_all_items(outcome.resources.iter().map(make_resource).collect()),
        leak_probe,
    ))
}

/// Attach a `_meta.warnings` array describing every in-effect
/// `SUB_LEAK_RISK` alert. Pure helper so the cfg-gated list helpers
/// share one implementation.
///
/// The MCP spec leaves `_meta` open-ended; we use `warnings` as a
/// stable namespaced key MCP clients can branch on. Empty alert lists
/// produce no `_meta` entry.
fn attach_leak_warnings(
    mut result: ListResourcesResult,
    leak_probe: Option<&Arc<dyn LeakWatcherProbe>>,
) -> ListResourcesResult {
    let alerts = leak_probe.map_or_else(Vec::new, |p| p.current_alerts());
    if alerts.is_empty() {
        return result;
    }
    let mut meta = result.meta.unwrap_or_default();
    meta.0
        .insert("warnings".to_string(), build_warnings_meta(&alerts));
    result.meta = Some(meta);
    result
}

fn build_warnings_meta(alerts: &[LeakRiskAlert]) -> JsonValue {
    let entries: Vec<JsonValue> = alerts.iter().map(alert_to_json).collect();
    JsonValue::Array(entries)
}

/// Encode a single [`LeakRiskAlert`] as the per-warning JSON object the
/// MCP `_meta.warnings` payload exposes. Pulled out so the parent
/// helper stays under the 30-line cognitive threshold.
fn alert_to_json(alert: &LeakRiskAlert) -> JsonValue {
    let mut obj = JsonMap::new();
    obj.insert(
        "code".to_string(),
        JsonValue::String("SUB_LEAK_RISK".to_string()),
    );
    obj.insert(
        "resource".to_string(),
        JsonValue::String(alert_canonical_uri(alert)),
    );
    obj.insert("age_ms".to_string(), JsonValue::Number(alert.age_ms.into()));
    obj.insert(
        "severity".to_string(),
        JsonValue::String(severity_label(alert.severity).to_string()),
    );
    obj.insert(
        "msg".to_string(),
        JsonValue::String(format!(
            "{} {} stayed Owned past the SUB_LEAK_RISK_WARN threshold",
            kind_label(alert.kind),
            alert.resource_id,
        )),
    );
    JsonValue::Object(obj)
}

const fn severity_label(s: LeakRiskSeverity) -> &'static str {
    match s {
        LeakRiskSeverity::Warn => "warn",
        LeakRiskSeverity::Kill => "kill",
    }
}

const fn kind_label(k: ResourceKind) -> &'static str {
    match k {
        ResourceKind::Shell => "shell",
        ResourceKind::Command => "command",
        ResourceKind::Transfer => "transfer",
        ResourceKind::Session => "session",
        ResourceKind::Forward => "forward",
        ResourceKind::Serial => "serial",
        ResourceKind::Rsync => "rsync",
    }
}

/// Render a single [`ResourceListing`] entry as an rmcp [`Resource`].
///
/// H16 ships placeholder mime types and minimal descriptions. H17 fills
/// v3 parity.
fn make_resource(entry: &ResourceListing) -> Resource {
    let (uri, name, description, mime) = describe_listing(entry);
    Resource::new(uri, name)
        .with_description(description)
        .with_mime_type(mime)
}

/// Map a [`ResourceListing`] variant onto display metadata for the rmcp
/// resource entry. H17 fills the v3-equivalent strings.
#[allow(
    clippy::too_many_lines,
    reason = "exhaustive match over up to 5 ResourceListing variants is naturally long; H17 extracts per-variant helpers"
)]
fn describe_listing(entry: &ResourceListing) -> (String, String, String, &'static str) {
    match entry {
        ResourceListing::Shell {
            uri,
            shell_id,
            session_id,
            term_type,
        } => (
            uri.clone(),
            format!(
                "Shell {} (session {})",
                shell_id.as_str(),
                session_id.as_str()
            ),
            format!(
                "PTY output buffer for shell {} ({term_type})",
                shell_id.as_str()
            ),
            "text/plain",
        ),
        ResourceListing::Command {
            uri,
            command_id,
            command,
            session_id,
        } => (
            uri.clone(),
            format!(
                "Command {} (session {})",
                command_id.as_str(),
                session_id.as_str()
            ),
            format!("Async command output stream — command: {command}"),
            "text/plain",
        ),
        ResourceListing::Transfer {
            uri,
            transfer_id,
            direction,
            session_id,
        } => (
            uri.clone(),
            format!(
                "Transfer {} ({} session {})",
                transfer_id.as_str(),
                direction,
                session_id.as_str()
            ),
            format!(
                "SFTP {direction} progress for transfer {}",
                transfer_id.as_str()
            ),
            "application/json",
        ),
        ResourceListing::Session {
            uri,
            session_id,
            host,
            healthy,
        } => (
            uri.clone(),
            format!("Session {} ({host})", session_id.as_str()),
            format!(
                "SSH session health snapshot for {host} (healthy={})",
                healthy.map_or("unknown", |h| if h { "true" } else { "false" })
            ),
            "application/json",
        ),
        ResourceListing::Forward {
            uri,
            forward_id,
            local_port,
            remote,
            session_id,
        } => (
            uri.clone(),
            format!(
                "Forward {} (local {local_port} -> {remote}, session {})",
                forward_id.as_str(),
                session_id.as_str()
            ),
            format!(
                "Port-forward event log for {} (local {local_port} -> {remote})",
                forward_id.as_str()
            ),
            "application/json",
        ),
    }
}

/// Handle `resources/read` for the v4 server (no `port_forward`).
///
/// # Errors
///
/// Propagates the use case error via [`map_resource_error`].
pub async fn read_resource_impl<ShR, CR, TR, SR, FR, OS, Sub>(
    use_case: &ReadResourceUseCase<ShR, CR, TR, SR, FR, OS, Sub>,
    request: ReadResourceRequestParams,
    ctx: &RequestContext<RoleServer>,
    peer_table: &Arc<PeerTable>,
) -> Result<ReadResourceResult, McpError>
where
    ShR: ShellRepository + Send + Sync,
    CR: CommandRepository + Send + Sync,
    TR: TransferRepository + Send + Sync,
    SR: SessionRepository + Send + Sync,
    FR: ForwardRepository + Send + Sync,
    OS: OutputStreamPort + Send + Sync,
    Sub: SubscriberRegistryPort,
{
    let handle = RmcpPeerHandle::resolve(ctx, peer_table);
    let peer_id = handle.id();
    if let Some(content) = try_serial_read(&request.uri, &peer_id, use_case.max_read_bytes()) {
        return Ok(ReadResourceResult::new(vec![content]));
    }
    let req = ReadResourceRequest {
        uri: request.uri,
        peer_id,
    };
    let outcome = use_case
        .execute(req)
        .await
        .map_err(|e| map_resource_error(&e))?;
    Ok(ReadResourceResult::new(vec![render_outcome(
        outcome,
        use_case.max_read_bytes(),
    )]))
}

/// Short-circuit `resources/read` for `serial://<id>/output` URIs.
///
/// v5.2 (ADR 0009) — serial state lives on the static
/// `SERIAL_REGISTRY` and is therefore reachable directly from the
/// MCP infra layer without going through the application read use
/// case. Returns `None` for any non-serial URI (or a URI that fails to
/// parse) so the caller can fall through to the existing flow.
///
/// Honors `?cursor=auto|<N>|0` exactly like the `shell://` / `command://`
/// / `forward://` read paths (BUG #11 / BUG #14): the query is parsed via
/// the shared `parse_uri` helper, `Auto` resolves against the per-peer
/// cursor cache in [`crate::adapters::serial::state`], and that cache is
/// advanced to the new tail after the read so a follow-up `?cursor=auto`
/// poll only sees fresh bytes.
fn try_serial_read(uri: &str, peer_id: &PeerId, max_read_bytes: usize) -> Option<ResourceContents> {
    let parsed = parse_uri(uri).ok()?;
    if parsed.kind != ResourceKind::Serial {
        return None;
    }
    let canonical = canonical_uri(ResourceKind::Serial, &parsed.id);
    let state = SERIAL_REGISTRY.get(&SerialId::new(parsed.id))?;
    let start = resolve_serial_start(parsed.cursor, peer_id, &canonical);
    let (data, cursor, buffer_size) = serial_fetch_window(&state, start, max_read_bytes);
    // Mirrors the shell/command/forward path in
    // `read_resource.rs::resolve_start_offset` callers: the ratcheted
    // return is discarded — the response reports the cursor computed
    // for *this* read, not a value a racing concurrent read may have
    // pushed higher in the meantime.
    let _new_cursor = advance_peer_cursor(peer_id, &canonical, cursor);
    let text = String::from_utf8_lossy(&data).into_owned();
    let meta = serde_json::json!({
        "cursor":      cursor,
        // `buffer_size` is the ring buffer's total length (see
        // `read_history`), not the slice served for THIS
        // read — matches the `buffer_size` contract used by
        // `build_stream_meta` for shell/command (cumulative length at
        // snapshot time, independent of the requested cursor window).
        "buffer_size": buffer_size,
        "kind":        "serial",
    });
    Some(ResourceContents::TextResourceContents {
        uri: canonical,
        mime_type: Some("text/plain".to_string()),
        text,
        meta: Some(serde_json::from_value(meta).unwrap_or_default()),
    })
}

/// Fetch the capped serial window at `start` and return it with the new
/// cursor and the full buffer length. Copies `O(window)` bytes.
fn serial_fetch_window(
    state: &SerialPortState,
    start: u64,
    max_read_bytes: usize,
) -> (Bytes, u64, u64) {
    // One byte of lookahead past the cap lets `serial_window` back off a
    // split code point while copying only the requested window.
    let fetch = if max_read_bytes == 0 {
        0
    } else {
        max_read_bytes.saturating_add(1)
    };
    let (data, buffer_size) = read_history_window(state, start, fetch);
    let start = start.min(buffer_size);
    let (data, cursor) = serial_window(&data, start, buffer_size, max_read_bytes);
    (data, cursor, buffer_size)
}

/// Bound the serial tail `data` (which starts at `start`) to
/// `max_read_bytes`, UTF-8 safe. Returns the served slice and the cursor
/// after the bytes it actually returned.
fn serial_window(
    data: &Bytes,
    start: u64,
    buffer_size: u64,
    max_read_bytes: usize,
) -> (Bytes, u64) {
    let proposed =
        usize::try_from(window_end(start, buffer_size, max_read_bytes).saturating_sub(start))
            .unwrap_or(usize::MAX);
    let end = utf8_safe_end(data, 0, proposed);
    let cursor = start.saturating_add(u64::try_from(end).unwrap_or(u64::MAX));
    (data.slice(..end), cursor)
}

/// Resolve the `serial://` read start offset from `?cursor=`.
///
/// Mirrors [`crate::application::read_resource`]'s (private)
/// `resolve_start_offset` helper used by the shell / command / forward
/// paths, except the `Auto` branch consults the local per-peer cursor
/// cache in [`crate::adapters::serial::state`] instead of a
/// [`SubscriberRegistryPort`] — see the cross-file note on
/// [`try_serial_read`].
fn resolve_serial_start(cursor: CursorMode, peer_id: &PeerId, canonical: &str) -> u64 {
    match cursor {
        CursorMode::Snapshot => 0,
        CursorMode::At(n) => n,
        CursorMode::Auto => peer_cursor(peer_id, canonical),
    }
}

/// Error mapping helper specific to the rsync read short-circuit.
///
/// Mirrors [`map_resource_error`] but pre-classifies
/// [`DomainError::ResourceGone`] onto `resource_not_found` so
/// the MCP host can branch on the not-found shape.
#[must_use]
pub fn rsync_read_error(err: &DomainError) -> McpError {
    map_resource_error(err)
}

/// Short-circuit `resources/read` for `rsync://<id>/progress` URIs.
///
/// ADR 0011 phase 3 — read the latest progress snapshot directly
/// from the [`RsyncSyncUseCase`].
///
/// Reads atomic counters in the
/// [`crate::domain::rsync::RsyncSession`] aggregate. Returns `None`
/// for any non-rsync URI so the caller can fall through to the
/// existing flow. Returns `Some(Err(...))` when the URI is rsync but
/// the id is unknown — the `ServerHandler` maps that onto
/// `RESOURCE_NOT_FOUND`.
///
/// # Errors
///
/// Surfaces [`DomainError::ResourceGone`] for unknown ids and
/// propagates any storage-layer error from the repository.
pub async fn try_rsync_read<W, Sf, Sfs, R, SR, Ssh, Idg, Cfg>(
    use_case: &RsyncSyncUseCase<W, Sf, Sfs, R, SR, Ssh, Idg, Cfg>,
    uri: &str,
) -> Option<Result<ResourceContents, DomainError>>
where
    W: RsyncTransportPort + Send + Sync + 'static,
    Sf: RsyncTransportPort + Send + Sync + 'static,
    Sfs: RsyncSftpFsPort + Send + Sync + 'static,
    R: RsyncRepository + Send + Sync + 'static,
    SR: SessionRepository + Send + Sync + 'static,
    Ssh: SshClientPort + Send + Sync + 'static,
    Idg: IdGeneratorPort + Send + Sync + 'static,
    Cfg: ConfigPort + Send + Sync + 'static,
{
    let id = parse_rsync_progress(uri)?;
    Some(render_rsync_progress(use_case, id).await)
}

async fn render_rsync_progress<W, Sf, Sfs, R, SR, Ssh, Idg, Cfg>(
    use_case: &RsyncSyncUseCase<W, Sf, Sfs, R, SR, Ssh, Idg, Cfg>,
    rsync_id: String,
) -> Result<ResourceContents, DomainError>
where
    W: RsyncTransportPort + Send + Sync + 'static,
    Sf: RsyncTransportPort + Send + Sync + 'static,
    Sfs: RsyncSftpFsPort + Send + Sync + 'static,
    R: RsyncRepository + Send + Sync + 'static,
    SR: SessionRepository + Send + Sync + 'static,
    Ssh: SshClientPort + Send + Sync + 'static,
    Idg: IdGeneratorPort + Send + Sync + 'static,
    Cfg: ConfigPort + Send + Sync + 'static,
{
    let id = RsyncId::new(rsync_id);
    let snapshot = use_case
        .try_stats(&id)
        .await?
        .ok_or_else(|| DomainError::ResourceGone(format!("rsync://{id}/progress")))?;
    let session_id = use_case.owning_session(&id).await?;
    let canonical = format!("rsync://{}/progress", snapshot.rsync_id);
    let body = rsync_progress_body(&snapshot, session_id.as_ref().map(SessionId::as_str));
    let meta = build_snapshot_meta("rsync", 0, rsync_status_label(&snapshot));
    Ok(ResourceContents::TextResourceContents {
        uri: canonical,
        mime_type: Some("application/json".to_string()),
        text: body,
        meta: Some(meta),
    })
}

/// Render the JSON body for a `rsync://<id>/progress` snapshot.
/// Mirrors the `transfer://` shape: a single JSON object with the
/// stable counter fields plus the latest [`crate::domain::rsync_status::RsyncStatus`]
/// label. Reads bypass the `_seq` cursor used by byte-stream
/// resources — rsync events are point-in-time aggregate counters
/// rebuilt on every read.
fn rsync_progress_body(snapshot: &RsyncStatsSnapshot, session_id: Option<&str>) -> String {
    let stats = &snapshot.stats;
    serde_json::json!({
        "rsync_id": snapshot.rsync_id.as_str(),
        "session_id": session_id,
        "status": rsync_status_label(snapshot),
        "files_total": stats.files_total,
        "files_done": stats.files_done,
        "bytes_total": stats.bytes_total,
        "bytes_transferred": stats.bytes_transferred,
        "bytes_skipped": stats.bytes_skipped,
        "files_deleted": stats.files_deleted,
        "files_failed": stats.files_failed,
    })
    .to_string()
}

const fn rsync_status_label(snapshot: &RsyncStatsSnapshot) -> &'static str {
    match snapshot.status {
        RsyncStatus::Pending => "pending",
        RsyncStatus::Probing => "probing",
        RsyncStatus::Running => "running",
        RsyncStatus::Completed => "completed",
        RsyncStatus::Failed => "failed",
        RsyncStatus::Cancelled => "cancelled",
    }
}

/// Parse an `rsync://<id>/progress` URI and extract the id segment.
/// Returns `None` for non-rsync URIs so the caller can fall through
/// to the regular dispatcher.
fn parse_rsync_progress(uri: &str) -> Option<String> {
    let (scheme, rest) = uri.split_once("://")?;
    if scheme != "rsync" {
        return None;
    }
    let (id, sub_path) = rest.split_once('/')?;
    if id.is_empty() || sub_path != "progress" {
        return None;
    }
    Some(id.to_string())
}

/// Append `rsync://<id>/progress` entries onto the [`ListResourcesResult`].
///
/// Mirrors the v6 `transfer://` injection — runs before the
/// leak-warning attachment so warnings see the full live URI set.
///
/// # Errors
///
/// Propagates any storage-layer error from the repository.
pub async fn attach_rsync_resources<W, Sf, Sfs, R, SR, Ssh, Idg, Cfg>(
    result: &mut ListResourcesResult,
    use_case: &RsyncSyncUseCase<W, Sf, Sfs, R, SR, Ssh, Idg, Cfg>,
) -> Result<(), DomainError>
where
    W: RsyncTransportPort + Send + Sync + 'static,
    Sf: RsyncTransportPort + Send + Sync + 'static,
    Sfs: RsyncSftpFsPort + Send + Sync + 'static,
    R: RsyncRepository + Send + Sync + 'static,
    SR: SessionRepository + Send + Sync + 'static,
    Ssh: SshClientPort + Send + Sync + 'static,
    Idg: IdGeneratorPort + Send + Sync + 'static,
    Cfg: ConfigPort + Send + Sync + 'static,
{
    let snapshots = use_case.list_active().await?;
    for snapshot in snapshots {
        let uri = format!("rsync://{}/progress", snapshot.rsync_id);
        let resource = Resource::new(uri.clone(), format!("Rsync {}", snapshot.rsync_id))
            .with_description(format!(
                "Rsync session {} progress (status={})",
                snapshot.rsync_id,
                rsync_status_label(&snapshot),
            ))
            .with_mime_type("application/json");
        result.resources.push(resource);
    }
    Ok(())
}

/// Render a [`ReadResourceOutcome`] as a single
/// [`ResourceContents::TextResourceContents`] entry, attaching the v3
/// `_meta` envelope (`cursor` / `buffer_size` / `last_seq` / `status` /
/// `kind`).
///
/// Per-variant rendering lives in
/// [`render_shell_outcome`] / [`render_command_outcome`] /
/// [`render_snapshot_outcome`]; this dispatcher only fans out.
#[allow(
    clippy::too_many_lines,
    reason = "destructuring four to five outcome variants requires explicit field bindings; further extraction hurts readability"
)]
fn render_outcome(outcome: ReadResourceOutcome, max_read_bytes: usize) -> ResourceContents {
    let (uri, text, mime, meta) = match outcome {
        ReadResourceOutcome::Shell {
            uri,
            data,
            cursor,
            buffer_size,
            last_seq,
            status,
        } => render_shell_outcome(uri, &data, cursor, buffer_size, last_seq, &status),
        ReadResourceOutcome::Command {
            uri,
            stdout,
            stderr,
            cursor,
            buffer_size,
            last_seq,
            status,
        } => {
            let body = render_command_body(&stdout, &stderr, &status, max_read_bytes);
            let meta = build_stream_meta("command", cursor, buffer_size, last_seq, &status);
            (uri, body, "text/plain", meta)
        }
        ReadResourceOutcome::Transfer {
            uri,
            json_payload,
            last_seq,
            status,
        } => render_snapshot_outcome("transfer", uri, json_payload, last_seq, &status),
        ReadResourceOutcome::Session {
            uri,
            json_payload,
            last_seq,
            status,
        } => render_snapshot_outcome("session", uri, json_payload, last_seq, &status),
        ReadResourceOutcome::Forward {
            uri,
            json_payload,
            last_seq,
            status,
        } => render_snapshot_outcome("forward", uri, json_payload, last_seq, &status),
    };
    ResourceContents::TextResourceContents {
        uri,
        mime_type: Some(mime.to_string()),
        text,
        meta: Some(meta),
    }
}

/// Per-variant render: shell PTY buffer slice as UTF-8 lossy text plus a
/// `_meta` envelope.
fn render_shell_outcome(
    uri: String,
    data: &[u8],
    cursor: u64,
    buffer_size: u64,
    last_seq: u64,
    status: &str,
) -> (String, String, &'static str, MetaObject) {
    let body = String::from_utf8_lossy(data).into_owned();
    let meta = build_stream_meta("shell", cursor, buffer_size, last_seq, status);
    (uri, body, "text/plain", meta)
}

/// Per-variant render: point-in-time JSON snapshot
/// (transfer / session / forward).
fn render_snapshot_outcome(
    kind: &'static str,
    uri: String,
    json_payload: String,
    last_seq: u64,
    status: &str,
) -> (String, String, &'static str, MetaObject) {
    let meta = build_snapshot_meta(kind, last_seq, status);
    (uri, json_payload, "application/json", meta)
}

/// Render the v3-style stdout/stderr block payload for a command read.
///
/// Mirrors v3 `render_output_block` invocations: one nonce per response
/// shared between the two blocks so callers can correlate them. The
/// combined payload is bounded by `max_read_bytes` (`0` disables the
/// bound), stdout first and stderr with the remainder, so the renderer
/// never drops a byte the read cursor already counted.
fn render_command_body(
    stdout: &[u8],
    stderr: &[u8],
    status: &str,
    max_read_bytes: usize,
) -> String {
    let cap = if max_read_bytes == 0 {
        usize::MAX
    } else {
        max_read_bytes
    };
    let stdout_end = stdout.len().min(cap);
    let stderr_end = stderr.len().min(cap.saturating_sub(stdout_end));
    let nonce = generate_nonce();
    let stdout_block = render_output_block(
        "stdout",
        &nonce,
        &stdout[..stdout_end],
        usize::MAX,
        Some(status),
    );
    let stderr_block = render_output_block(
        "stderr",
        &nonce,
        &stderr[..stderr_end],
        usize::MAX,
        Some(status),
    );
    format!("{stdout_block}\n{stderr_block}")
}

/// Build the `_meta` envelope for byte-stream resources (shell / command).
fn build_stream_meta(
    kind: &str,
    cursor: u64,
    buffer_size: u64,
    last_seq: u64,
    status: &str,
) -> MetaObject {
    let mut map = JsonMap::new();
    map.insert("kind".to_string(), JsonValue::from(kind));
    map.insert("cursor".to_string(), JsonValue::from(cursor));
    map.insert("buffer_size".to_string(), JsonValue::from(buffer_size));
    map.insert("last_seq".to_string(), JsonValue::from(last_seq));
    map.insert("status".to_string(), JsonValue::from(status));
    MetaObject(map)
}

/// Build the `_meta` envelope for point-in-time snapshots
/// (transfer / session / forward) — no cursor, no buffer size.
fn build_snapshot_meta(kind: &str, last_seq: u64, status: &str) -> MetaObject {
    let mut map = JsonMap::new();
    map.insert("kind".to_string(), JsonValue::from(kind));
    map.insert("last_seq".to_string(), JsonValue::from(last_seq));
    map.insert("status".to_string(), JsonValue::from(status));
    MetaObject(map)
}

/// Handle `resources/subscribe` for the v4 server.
///
/// # Errors
///
/// Propagates the use case error via [`map_resource_error`].
pub async fn subscribe_impl<ShR, CR, TR, SR, Sub>(
    use_case: &SubscribeResourceUseCase<ShR, CR, TR, SR, Sub>,
    request: SubscribeRequestParams,
    ctx: &RequestContext<RoleServer>,
    peer_table: &Arc<PeerTable>,
) -> Result<(), McpError>
where
    ShR: ShellRepository + Send + Sync,
    CR: CommandRepository + Send + Sync,
    TR: TransferRepository + Send + Sync,
    SR: SessionRepository + Send + Sync,
    Sub: SubscriberRegistryAsync + Send + Sync,
{
    let handle: Arc<dyn PeerHandle> = Arc::new(RmcpPeerHandle::resolve(ctx, peer_table));
    use_case
        .execute(SubscribeResourceRequest {
            uri: request.uri,
            peer: handle,
        })
        .await
        .map(|_outcome| ())
        .map_err(|e| map_resource_error(&e))
}

/// Handle `resources/unsubscribe` for the v4 server.
///
/// Resolves the [`PeerHandle`] through the shared [`PeerTable`] keyed by
/// the transport-level [`crate::infra::mcp::peer_handle::PeerKey`] derived from
/// `ctx`, so the [`crate::domain::peer_id::PeerId`] always matches the one
/// `subscribe` minted on the same connection. Without this fix
/// `unsubscribe` was a no-op (every call minted a fresh `UUIDv4`).
///
/// # Errors
///
/// Propagates the use case error via [`map_resource_error`].
pub async fn unsubscribe_impl<Sub>(
    use_case: &UnsubscribeResourceUseCase<Sub>,
    request: UnsubscribeRequestParams,
    ctx: &RequestContext<RoleServer>,
    peer_table: &Arc<PeerTable>,
) -> Result<(), McpError>
where
    Sub: SubscriberRegistryAsync + Send + Sync,
{
    let handle = RmcpPeerHandle::resolve(ctx, peer_table);
    let peer_id = handle.id();
    use_case
        .execute(UnsubscribeResourceRequest {
            uri: request.uri,
            peer_id,
        })
        .await
        .map(|_outcome| ())
        .map_err(|e| map_resource_error(&e))
}

#[cfg(test)]
mod tests {
    use super::attach_leak_warnings;
    use super::try_serial_read;
    use super::{map_resource_error, render_outcome};
    use crate::adapters::lifecycle::leak_risk_severity::LeakRiskSeverity;
    use crate::adapters::serial::state::SerialConfig;
    use crate::adapters::serial::state::append_history_for_test;
    use crate::adapters::serial::state::build_port_state;
    use crate::infra::mcp::resource_handlers::DomainError;
    use crate::infra::mcp::resource_handlers::LeakRiskAlert;
    use crate::infra::mcp::resource_handlers::LeakWatcherProbe;
    use crate::infra::mcp::resource_handlers::PeerId;
    use crate::infra::mcp::resource_handlers::ReadResourceOutcome;
    use crate::infra::mcp::resource_handlers::SERIAL_REGISTRY;
    use crate::infra::mcp::resource_handlers::SerialPortState;
    use crate::ports::resource_kind::ResourceKind;
    use bytes::Bytes;
    use rmcp::model::ListResourcesResult;
    use rmcp::model::ResourceContents;
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    #[test]
    fn invalid_argument_maps_to_invalid_params() {
        let err = map_resource_error(&DomainError::InvalidArgument("x".to_string()));
        assert!(err.message.contains('x'));
    }

    #[test]
    fn transport_error_maps_to_internal_error() {
        let err = map_resource_error(&DomainError::Transport("boom".to_string()));
        assert!(err.message.contains("boom"));
    }

    #[test]
    fn read_resource_shell_returns_bytes_and_meta() {
        let outcome = ReadResourceOutcome::Shell {
            uri: "shell://sh-1/output".to_string(),
            data: Bytes::from_static(b"hello world"),
            cursor: 11,
            buffer_size: 11,
            last_seq: 3,
            status: "open".to_string(),
        };
        let contents = render_outcome(outcome, 64 * 1024);
        match contents {
            ResourceContents::TextResourceContents {
                uri,
                mime_type,
                text,
                meta,
            } => {
                assert_eq!(uri, "shell://sh-1/output");
                assert_eq!(mime_type.as_deref(), Some("text/plain"));
                assert_eq!(text, "hello world");
                let meta = meta.expect("meta envelope must be set on shell read");
                assert_eq!(meta.0.get("kind").and_then(|v| v.as_str()), Some("shell"));
                assert_eq!(meta.0.get("cursor").and_then(|v| v.as_u64()), Some(11));
                assert_eq!(meta.0.get("buffer_size").and_then(|v| v.as_u64()), Some(11));
                assert_eq!(meta.0.get("last_seq").and_then(|v| v.as_u64()), Some(3));
                assert_eq!(meta.0.get("status").and_then(|v| v.as_str()), Some("open"));
            }
            other => panic!("unexpected contents variant: {other:?}"),
        }
    }

    #[test]
    fn read_resource_command_returns_block_payload_with_meta() {
        let outcome = ReadResourceOutcome::Command {
            uri: "command://c-1/output".to_string(),
            stdout: Bytes::from_static(b"hi"),
            stderr: Bytes::from_static(b"err"),
            cursor: 5,
            buffer_size: 5,
            last_seq: 7,
            status: "running".to_string(),
        };
        let contents = render_outcome(outcome, 64 * 1024);
        match contents {
            ResourceContents::TextResourceContents {
                mime_type,
                text,
                meta,
                ..
            } => {
                assert_eq!(mime_type.as_deref(), Some("text/plain"));
                assert!(
                    text.contains("--- stdout ["),
                    "missing v3 stdout block: {text}"
                );
                assert!(
                    text.contains("--- stderr ["),
                    "missing v3 stderr block: {text}"
                );
                assert!(text.contains("hi"), "stdout payload missing: {text}");
                assert!(text.contains("err"), "stderr payload missing: {text}");
                let meta = meta.expect("meta envelope must be set on command read");
                assert_eq!(meta.0.get("kind").and_then(|v| v.as_str()), Some("command"));
                assert_eq!(meta.0.get("cursor").and_then(|v| v.as_u64()), Some(5));
                assert_eq!(meta.0.get("last_seq").and_then(|v| v.as_u64()), Some(7));
            }
            other => panic!("unexpected contents variant: {other:?}"),
        }
    }

    #[test]
    fn read_resource_transfer_returns_json_payload_and_meta() {
        let outcome = ReadResourceOutcome::Transfer {
            uri: "transfer://t-1/progress".to_string(),
            json_payload: r#"{"transfer_id":"t-1","status":"running"}"#.to_string(),
            last_seq: 12,
            status: "running".to_string(),
        };
        let contents = render_outcome(outcome, 64 * 1024);
        match contents {
            ResourceContents::TextResourceContents {
                mime_type,
                text,
                meta,
                ..
            } => {
                assert_eq!(mime_type.as_deref(), Some("application/json"));
                assert!(text.contains("t-1"));
                let meta = meta.expect("meta envelope must be set on transfer read");
                assert_eq!(
                    meta.0.get("kind").and_then(|v| v.as_str()),
                    Some("transfer")
                );
                assert_eq!(meta.0.get("last_seq").and_then(|v| v.as_u64()), Some(12));
                assert_eq!(
                    meta.0.get("status").and_then(|v| v.as_str()),
                    Some("running")
                );
                // No cursor/buffer_size on point-in-time snapshots.
                assert!(meta.0.get("cursor").is_none());
                assert!(meta.0.get("buffer_size").is_none());
            }
            other => panic!("unexpected contents variant: {other:?}"),
        }
    }

    #[test]
    fn command_render_does_not_drop_bytes_counted_into_the_cursor() {
        const STDOUT_LEN: usize = 100 * 1024;
        for cap in [128 * 1024, 0] {
            let outcome = ReadResourceOutcome::Command {
                uri: "command://c-big/output".to_string(),
                stdout: Bytes::from(vec![b'z'; STDOUT_LEN]),
                stderr: Bytes::new(),
                cursor: STDOUT_LEN as u64,
                buffer_size: STDOUT_LEN as u64,
                last_seq: 3,
                status: "completed".to_string(),
            };
            let contents = render_outcome(outcome, cap);
            match contents {
                ResourceContents::TextResourceContents { text, meta, .. } => {
                    assert_eq!(text.matches('z').count(), STDOUT_LEN, "cap {cap}");
                    let meta = meta.expect("meta envelope must be set on command read");
                    assert_eq!(
                        meta.0.get("cursor").and_then(serde_json::Value::as_u64),
                        Some(STDOUT_LEN as u64)
                    );
                }
                other => panic!("unexpected contents variant: {other:?}"),
            }
        }
    }

    #[test]
    fn command_render_honours_the_resolved_cap() {
        // The nonce is hex and the annotation words carry no `z`/`q`.
        let stdout = vec![b'z'; 8 * 1024];
        let stderr = vec![b'q'; 8 * 1024];
        let body = super::render_command_body(&stdout, &stderr, "running", 4 * 1024);
        assert_eq!(body.matches('z').count(), 4 * 1024);
        assert_eq!(body.matches('q').count(), 0);
    }

    // -- v5 Phase 3 — list_resources WARN injection ------------------------

    /// Test-only fake probe returning a fixed list.
    #[derive(Debug)]
    struct StubProbe {
        alerts: Vec<LeakRiskAlert>,
    }

    impl LeakWatcherProbe for StubProbe {
        fn current_alerts(&self) -> Vec<LeakRiskAlert> {
            self.alerts.clone()
        }
        fn alert_for(&self, kind: ResourceKind, resource_id: &str) -> Option<LeakRiskAlert> {
            self.alerts
                .iter()
                .find(|a| a.kind == kind && a.resource_id == resource_id)
                .cloned()
        }
        fn alert_for_uri(&self, _uri: &str) -> Option<LeakRiskAlert> {
            None
        }
    }

    fn warn_alert(kind: ResourceKind, id: &str, age_ms: u64) -> LeakRiskAlert {
        LeakRiskAlert {
            kind,
            resource_id: id.to_string(),
            age_ms,
            severity: LeakRiskSeverity::Warn,
        }
    }

    #[test]
    fn attach_leak_warnings_with_no_probe_keeps_meta_unset() {
        let result = ListResourcesResult::with_all_items(vec![]);
        let attached = attach_leak_warnings(result, None);
        assert!(
            attached.meta.is_none(),
            "missing probe must leave _meta untouched"
        );
    }

    #[test]
    fn attach_leak_warnings_with_empty_alerts_keeps_meta_unset() {
        let probe: Arc<dyn LeakWatcherProbe> = Arc::new(StubProbe { alerts: vec![] });
        let result = ListResourcesResult::with_all_items(vec![]);
        let attached = attach_leak_warnings(result, Some(&probe));
        assert!(
            attached.meta.is_none(),
            "empty alerts must leave _meta untouched"
        );
    }

    #[test]
    fn attach_leak_warnings_populates_meta_with_alert_entries() {
        let alerts = vec![
            warn_alert(ResourceKind::Shell, "leaky-shell", 2_500),
            warn_alert(ResourceKind::Command, "leaky-cmd", 4_000),
        ];
        let probe: Arc<dyn LeakWatcherProbe> = Arc::new(StubProbe { alerts });
        let result = ListResourcesResult::with_all_items(vec![]);
        let attached = attach_leak_warnings(result, Some(&probe));
        let meta = attached.meta.expect("meta must be populated");
        let warnings = meta.0.get("warnings").expect("warnings key present");
        let arr = warnings.as_array().expect("warnings is array");
        assert_eq!(arr.len(), 2);
        let first = &arr[0];
        assert_eq!(
            first.get("code").and_then(|v| v.as_str()),
            Some("SUB_LEAK_RISK")
        );
        assert_eq!(
            first.get("resource").and_then(|v| v.as_str()),
            Some("shell://leaky-shell/output")
        );
        assert_eq!(first.get("severity").and_then(|v| v.as_str()), Some("warn"));
    }

    // -- serial read cap -------------------------------------------------

    fn register_test_port() -> Arc<SerialPortState> {
        let (state, _write_rx) = build_port_state(&SerialConfig::new("/dev/null", 9_600));
        SERIAL_REGISTRY.insert_for_test(Arc::clone(&state));
        state
    }

    fn serial_text(contents: ResourceContents) -> (String, u64, u64) {
        match contents {
            ResourceContents::TextResourceContents { text, meta, .. } => {
                let meta = meta.expect("serial read must carry a meta envelope");
                let cursor = meta
                    .0
                    .get("cursor")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0);
                let buffer_size = meta
                    .0
                    .get("buffer_size")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0);
                (text, cursor, buffer_size)
            }
            other => panic!("unexpected contents variant: {other:?}"),
        }
    }

    #[test]
    fn read_serial_is_capped_per_call() {
        let state = register_test_port();
        append_history_for_test(&state, &[b'a'; 100]);
        let peer = PeerId::new("peer-serial-cap".to_string());
        let (text, cursor, buffer_size) =
            serial_text(try_serial_read(&state.uri(), &peer, 10).expect("serial read"));
        assert_eq!(text.len(), 10);
        assert_eq!(cursor, 10);
        assert_eq!(buffer_size, 100);
    }

    #[test]
    fn serial_auto_cursor_paginates_without_skip_or_freeze() {
        let state = register_test_port();
        append_history_for_test(&state, b"abcdefghijklmnopqrstuvwx");
        let peer = PeerId::new("peer-serial-page".to_string());
        let uri = format!("{}?cursor=auto", state.uri());
        let mut collected = Vec::new();
        let mut last_cursor = 0;
        loop {
            let (text, cursor, buffer_size) =
                serial_text(try_serial_read(&uri, &peer, 8).expect("serial read"));
            assert!(cursor >= last_cursor, "cursor went backwards");
            assert_eq!(buffer_size, 24);
            last_cursor = cursor;
            if text.is_empty() {
                break;
            }
            collected.extend_from_slice(text.as_bytes());
        }
        assert_eq!(collected, b"abcdefghijklmnopqrstuvwx");
        assert_eq!(last_cursor, 24);
    }

    #[test]
    fn auto_cursor_survives_a_ring_wrap() {
        let state = register_test_port();
        state.max_buffer_size.store(8, Ordering::Relaxed);
        append_history_for_test(&state, b"01234567");
        let peer = PeerId::new("peer-serial-wrap".to_string());
        let uri = format!("{}?cursor=auto", state.uri());
        let (first, _, _) = serial_text(try_serial_read(&uri, &peer, 64).expect("first read"));
        assert_eq!(first, "01234567");
        append_history_for_test(&state, b"89abcdef");
        let (second, _, _) = serial_text(try_serial_read(&uri, &peer, 64).expect("second read"));
        assert_eq!(second, "89abcdef");
    }
}

// ---------------------------------------------------------------------------
// Test stub helpers — keep clippy happy when use cases are not exported
// ---------------------------------------------------------------------------

// (Intentionally no internal helpers exposed beyond the public API — the
// dependent rmcp `ServerHandler` impl in `tool_router.rs` calls every
// helper above directly.)
