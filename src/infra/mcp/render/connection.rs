//! Connection-domain markdown renderers.
//!
//! Mirrors v3 `src/mcp/message/builder.rs` — `ConnectOkBuilder`,
//! `ConnectSuggestedBuilder`, `render_disconnect_ok`, `ListSessionsBuilder`,
//! `render_disconnect_agent` — but takes the v4 use case Outcomes as
//! input.

use crate::adapters::lifecycle::leak_risk::LeakRiskAlert;
use crate::adapters::lifecycle::leak_risk::alert_canonical_uri;
use crate::adapters::lifecycle::leak_risk_severity::LeakRiskSeverity;
use crate::application::connect_outcome::ConnectOutcome;
use crate::application::disconnect_agent_outcome::DisconnectAgentOutcome;
use crate::application::disconnect_outcome::DisconnectOutcome;
use crate::application::list_sessions_outcome::ListSessionsOutcome;
use crate::application::list_sessions_outcome::SessionCounts;
use crate::domain::agent_id::AgentId;
use crate::domain::session::SessionEntity;
use crate::infra::mcp::helpers::output::sanitize_value;
use crate::infra::mcp::render::append_next_line;
use crate::ports::resource_kind::ResourceKind;
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::fmt;
use std::time::Duration;

/// Threshold (per-agent session count) above which the list-sessions
/// renderer appends an anti-leak HINT line nudging the LLM toward
/// `ssh_disconnect_agent`. Improvement D — see `feat/v4.4-llm-steering`.
const ANTI_LEAK_HINT_THRESHOLD: usize = 5;

/// Successor line shared by the empty and the summary `ssh_sessions`
/// replies: there is no entry to act on, so the only useful next step is a
/// fresh connection.
const NEXT_CONNECT_HINT: &str = "ssh_connect(address=..., username=..., agent_id=..., reuse=auto) (then sub_open uri=session://<SESSION_ID>/health for health monitoring)";

/// Render a [`ConnectOutcome`] as the v3 `SSH_CONNECT` block.
#[must_use]
pub fn connect_render(outcome: ConnectOutcome) -> String {
    match outcome {
        ConnectOutcome::Connected {
            session,
            replaced,
            retries,
            persistent,
            inactivity_timeout,
        } => render_connected(&session, replaced, retries, persistent, inactivity_timeout),
        ConnectOutcome::Reused {
            session,
            persistent,
            inactivity_timeout,
        } => render_reused(&session, persistent, inactivity_timeout),
        ConnectOutcome::Suggested { matches } => render_suggested(&matches),
    }
}

fn render_connected(
    session: &SessionEntity,
    replaced: usize,
    retries: u32,
    persistent: bool,
    inactivity_timeout: Duration,
) -> String {
    let host = format_host(session);
    let mut out = String::with_capacity(288);
    out.push_str("SSH_CONNECT: OK\n");
    out.push_str("SESSION_ID: ");
    out.push_str(session.id.as_str());
    out.push_str("\nHOST: ");
    out.push_str(&sanitize_value(&session.username));
    out.push('@');
    out.push_str(&sanitize_value(&host));
    if let Some(agent) = session.agent_id.as_ref() {
        out.push_str("\nAGENT_ID: ");
        out.push_str(&sanitize_value(agent.as_str()));
    }
    out.push_str("\nRETRY: ");
    out.push_str(&retries.to_string());
    append_lifetime(
        &mut out,
        session.connected_at,
        persistent,
        inactivity_timeout,
    );
    if replaced > 0 {
        out.push_str("\nREPLACED: ");
        out.push_str(&replaced.to_string());
    }
    append_next_line(&mut out, &next_for_session(session.id.as_str()));
    out
}

fn render_reused(
    session: &SessionEntity,
    persistent: bool,
    inactivity_timeout: Duration,
) -> String {
    let host = format_host(session);
    let mut out = String::with_capacity(256);
    out.push_str("SSH_CONNECT: REUSED\n");
    out.push_str("SESSION_ID: ");
    out.push_str(session.id.as_str());
    out.push_str("\nHOST: ");
    out.push_str(&sanitize_value(&session.username));
    out.push('@');
    out.push_str(&sanitize_value(&host));
    if let Some(agent) = session.agent_id.as_ref() {
        out.push_str("\nAGENT_ID: ");
        out.push_str(&sanitize_value(agent.as_str()));
    }
    append_lifetime(
        &mut out,
        session.connected_at,
        persistent,
        inactivity_timeout,
    );
    append_next_line(&mut out, &next_for_session(session.id.as_str()));
    out
}

/// Successor tools after a connect-style response — execute / shell-open
/// / disconnect, each pre-filled with the freshly minted `SESSION_ID`.
/// Successor tools after `ssh_connect: OK | REUSED` — spawn a resource
/// (command / shell / transfer / forward) whose ID becomes the target of
/// `sub_open` for push-first observation, then `ssh_disconnect`
/// (or `ssh_disconnect_agent` / `ssh_disconnect_many`) to close.
///
/// v5 narrative closure: the trailing `(then sub_open ...)` reminds
/// 27B-class models that every spawned ID is a push-stream entry point,
/// not a poll target.
fn next_for_session(session_id: &str) -> String {
    format!(
        "ssh_exec(session_id={session_id}, command=...) | \
         ssh_shell_open(session_id={session_id}) | \
         ssh_upload(session_id={session_id}, ...) | \
         ssh_disconnect(session_id={session_id}) \
         (each spawn returns an ID that sub_open streams as push)"
    )
}

/// Append either `PERSISTENT: true` (when the session opts out of the
/// inactivity sweeper) or `EXPIRES_AT: <rfc3339>` (deadline = `connected_at`
/// plus the configured inactivity timeout). LLM steering: clients can ping
/// before the TTL fires. Improvement B — see `feat/v4.4-llm-steering`.
fn append_lifetime(
    out: &mut String,
    connected_at: DateTime<Utc>,
    persistent: bool,
    inactivity_timeout: Duration,
) {
    if persistent {
        out.push_str("\nPERSISTENT: true");
        return;
    }
    out.push_str("\nPERSISTENT: false");
    if let Some(expires_at) = compute_expires_at(connected_at, inactivity_timeout) {
        out.push_str("\nEXPIRES_AT: ");
        out.push_str(&expires_at.to_rfc3339());
    }
}

/// Saturating add `inactivity_timeout` to `connected_at`. Returns `None`
/// when the timeout is zero (treat zero as "never expires" — the
/// inactivity sweeper is disabled).
fn compute_expires_at(
    connected_at: DateTime<Utc>,
    inactivity_timeout: Duration,
) -> Option<DateTime<Utc>> {
    if inactivity_timeout.is_zero() {
        return None;
    }
    let secs = i64::try_from(inactivity_timeout.as_secs()).ok()?;
    let dur = chrono::TimeDelta::try_seconds(secs)?;
    connected_at.checked_add_signed(dur)
}

fn render_suggested(matches: &[SessionEntity]) -> String {
    if matches.len() == 1
        && let Some(m) = matches.first()
    {
        return render_suggested_single(m);
    }
    render_suggested_multi(matches)
}

fn render_suggested_single(m: &SessionEntity) -> String {
    let host = format_host(m);
    let mut out = String::with_capacity(320);
    out.push_str("SSH_CONNECT: SUGGESTED\nEXISTING_SESSION_ID: ");
    out.push_str(m.id.as_str());
    out.push_str("\nHOST: ");
    out.push_str(&sanitize_value(&m.username));
    out.push('@');
    out.push_str(&sanitize_value(&host));
    if let Some(agent) = m.agent_id.as_ref() {
        out.push_str("\nAGENT_ID: ");
        out.push_str(&sanitize_value(agent.as_str()));
    }
    if let Some(name) = m.name.as_ref() {
        out.push_str("\nNAME: ");
        out.push_str(&sanitize_value(name));
    }
    out.push_str("\nCONNECTED_AT: ");
    out.push_str(&m.connected_at.to_rfc3339());
    out.push_str("\nHEALTHY: ");
    out.push_str(if m.healthy.unwrap_or(false) {
        "true"
    } else {
        "false"
    });
    out.push_str("\nHINT: use existing SESSION_ID, or retry with reuse=\"force_new\"");
    append_next_line(&mut out, &next_for_suggested(m.id.as_str()));
    out
}

fn render_suggested_multi(matches: &[SessionEntity]) -> String {
    let mut out = String::with_capacity(64 + matches.len() * 128);
    out.push_str("SSH_CONNECT: SUGGESTED\nMATCHES: ");
    out.push_str(&matches.len().to_string());
    for m in matches {
        out.push_str("\n- ");
        out.push_str(m.id.as_str());
        out.push(' ');
        out.push_str(&sanitize_value(&m.username));
        out.push('@');
        out.push_str(&sanitize_value(&format_host(m)));
        append_match_decorations(&mut out, m);
    }
    out.push_str("\nHINT: pick an existing SESSION_ID, or retry with reuse=\"force_new\"");
    append_next_line(&mut out, &next_for_suggested("<existing>"));
    out
}

/// Successor tools after a `SUGGESTED` response — caller picks an
/// existing `session_id` or forces a new connection.
fn next_for_suggested(session_id: &str) -> String {
    format!(
        "ssh_connect(session_id={session_id}) | \
         ssh_connect(reuse=\"force_new\")"
    )
}

#[allow(
    clippy::useless_let_if_seq,
    reason = "accumulator tracking multiple optional fields is clearer than nested if/else"
)]
fn append_match_decorations(out: &mut String, m: &SessionEntity) {
    out.push_str(" [");
    let mut wrote_field = false;
    if let Some(agent) = m.agent_id.as_ref() {
        out.push_str("agent: ");
        out.push_str(&sanitize_value(agent.as_str()));
        wrote_field = true;
    }
    if let Some(name) = m.name.as_ref() {
        if wrote_field {
            out.push_str(", ");
        }
        out.push_str("name: ");
        out.push_str(&sanitize_value(name));
        wrote_field = true;
    }
    if wrote_field {
        out.push_str(", ");
    }
    out.push_str("connected: ");
    out.push_str(extract_time(&m.connected_at.to_rfc3339()));
    out.push_str(", ");
    out.push_str(if m.healthy.unwrap_or(false) {
        "healthy"
    } else {
        "unhealthy"
    });
    out.push(']');
}

/// Extract `HH:MM:SS` from an RFC 3339 timestamp.
fn extract_time(ts: &str) -> &str {
    let Some((_, rest)) = ts.split_once('T') else {
        return ts;
    };
    let end = rest.find(['Z', '+', '-']).unwrap_or(rest.len());
    &rest[..end]
}

/// Format the host portion of a session entity, omitting the default port.
fn format_host(session: &SessionEntity) -> String {
    let host = session.address.host();
    let port = session.address.port();
    if port == 22 {
        return host.to_string();
    }
    format!("{host}:{port}")
}

/// Render a [`DisconnectOutcome`] as the v3 `SSH_DISCONNECT` block.
#[must_use]
pub fn disconnect_render(outcome: &DisconnectOutcome) -> String {
    let mut out = String::with_capacity(48);
    out.push_str("SSH_DISCONNECT: OK\nSESSION_ID: ");
    out.push_str(outcome.session_id.as_str());
    out
}

/// Render a [`ListSessionsOutcome`] as the v3 `SSH_SESSIONS` block.
///
/// Equivalent to [`list_sessions_render`] with an empty
/// alert slice. Kept as a thin shim so tests + downstream callers that
/// have not migrated to the leak-watcher probe stay source-compatible.
#[must_use]
pub fn list_sessions_render(outcome: ListSessionsOutcome) -> String {
    sessions_warned_render(outcome, &[])
}

/// Render a [`ListSessionsOutcome`] and append a `WARN: SUB_LEAK_RISK
/// <uri>` line for each [`LeakRiskAlert`] supplied. Empty `alerts`
/// produces the same output as [`list_sessions_render`].
#[must_use]
pub fn sessions_warned_render(outcome: ListSessionsOutcome, alerts: &[LeakRiskAlert]) -> String {
    let ListSessionsOutcome {
        healthy,
        removed_dead: _,
        total,
        counts: _,
    } = outcome;
    if healthy.is_empty() && total == 0 && alerts.is_empty() {
        return format!("SSH_SESSIONS: OK\nCOUNT: 0\nNEXT: {NEXT_CONNECT_HINT}");
    }
    let mut out = String::with_capacity(64 + healthy.len() * 128 + alerts.len() * 96);
    out.push_str("SSH_SESSIONS: OK\nCOUNT: ");
    out.push_str(&healthy.len().to_string());
    if total > healthy.len() {
        out.push_str(" (showing ");
        out.push_str(&healthy.len().to_string());
        out.push_str(" of ");
        out.push_str(&total.to_string());
        out.push(')');
    }
    for s in &healthy {
        out.push_str("\n- ");
        append_session_item(&mut out, s);
    }
    append_anti_leak(&mut out, &healthy);
    append_leak_warnings(&mut out, alerts);
    append_next_line(&mut out, &hint_list_sessions(&healthy));
    out
}

/// Render a grouped [`ListSessionsOutcome`] summary block: `TOTAL`, one
/// `BY_<KEY>:` line per grouping key, the leak `WARN:` tail and the
/// successor line, with no per-session entries and no `COUNT` line.
#[must_use]
pub fn sessions_summary_render(outcome: &ListSessionsOutcome, alerts: &[LeakRiskAlert]) -> String {
    let empty = SessionCounts::default();
    let counts = outcome.counts.as_ref().unwrap_or(&empty);
    let mut out = String::with_capacity(192 + alerts.len() * 96);
    out.push_str("SSH_SESSIONS: OK\nTOTAL: ");
    out.push_str(&outcome.total.to_string());
    append_count_pairs(&mut out, "\nBY_AGENT:", &counts.by_agent);
    append_count_pairs(&mut out, "\nBY_HOST:", &counts.by_host);
    out.push_str("\nBY_HEALTH: healthy=");
    out.push_str(&counts.by_health.healthy.to_string());
    out.push_str(" unhealthy=");
    out.push_str(&counts.by_health.unhealthy.to_string());
    out.push_str(" unknown=");
    out.push_str(&counts.by_health.unknown.to_string());
    append_leak_warnings(&mut out, alerts);
    out.push_str("\nNEXT: ");
    out.push_str(NEXT_CONNECT_HINT);
    out
}

/// Append `<label> <key>=<n> ...` pairs in map order (deterministic for
/// the `BTreeMap` callers).
pub(crate) fn append_count_pairs<K: fmt::Display>(
    out: &mut String,
    label: &str,
    counts: &BTreeMap<K, usize>,
) {
    out.push_str(label);
    for (key, count) in counts {
        out.push(' ');
        out.push_str(&sanitize_value(&key.to_string()));
        out.push('=');
        out.push_str(&count.to_string());
    }
}

/// Append one `WARN: SUB_LEAK_RISK <uri> [severity=...]` line per
/// alert. Used by every list-style render — kept here so the format is
/// single-sourced.
pub(crate) fn append_leak_warnings(out: &mut String, alerts: &[LeakRiskAlert]) {
    for alert in alerts {
        out.push_str("\nWARN: SUB_LEAK_RISK ");
        out.push_str(&alert_canonical_uri(alert));
        out.push_str(" age_ms=");
        out.push_str(&alert.age_ms.to_string());
        out.push_str(" severity=");
        out.push_str(severity_label(alert.severity));
    }
}

/// Build the `warnings` array for the structured-content payload.
/// Mirrors the markdown emitted by [`append_leak_warnings`] so
/// MCP clients can parse either surface to the same set of resources.
pub(crate) fn warnings_value(alerts: &[LeakRiskAlert]) -> Value {
    let entries: Vec<Value> = alerts
        .iter()
        .map(|alert| {
            json!({
                "code":     "SUB_LEAK_RISK",
                "resource": alert_canonical_uri(alert),
                "kind":     resource_kind_label(alert.kind),
                "age_ms":   alert.age_ms,
                "severity": severity_label(alert.severity),
                "msg":      format!(
                    "{kind} {id} stayed Owned past the SUB_LEAK_RISK_WARN threshold; consider closing or subscribing.",
                    kind = resource_kind_label(alert.kind),
                    id   = alert.resource_id,
                ),
            })
        })
        .collect();
    Value::Array(entries)
}

const fn severity_label(s: LeakRiskSeverity) -> &'static str {
    match s {
        LeakRiskSeverity::Warn => "warn",
        LeakRiskSeverity::Kill => "kill",
    }
}

const fn resource_kind_label(k: ResourceKind) -> &'static str {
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

/// Successor tools after a non-empty `ssh_sessions` — observe a
/// session via push (`sub_open session://<id>/health`), bulk-cleanup
/// with `ssh_disconnect_agent` when an agent owns sessions, or a
/// targeted `ssh_disconnect` against any listed `session_id`.
///
/// v5 narrative closure: subscribe listed FIRST so discovery flows
/// terminate in a push lane, not in poll/teardown.
fn hint_list_sessions(healthy: &[SessionEntity]) -> String {
    let agent = healthy
        .iter()
        .find_map(|s| s.agent_id.as_ref().map(AgentId::as_str));
    let session_id = healthy.first().map_or("<id>", |s| s.id.as_str());
    agent.map_or_else(
        || {
            format!(
                "sub_open uri=session://{session_id}/health | \
                 ssh_disconnect(session_id={session_id})"
            )
        },
        |agent_id| {
            format!(
                "sub_open uri=session://{session_id}/health | \
                 ssh_disconnect_agent(agent_id={agent_id}) | \
                 ssh_disconnect(session_id={session_id})"
            )
        },
    )
}

/// When any agent owns more than [`ANTI_LEAK_HINT_THRESHOLD`] healthy
/// sessions, append a `HINT` line nudging the LLM toward
/// `ssh_disconnect_agent`. Improvement D — see `feat/v4.4-llm-steering`.
fn append_anti_leak(out: &mut String, healthy: &[SessionEntity]) {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for s in healthy {
        if let Some(agent) = s.agent_id.as_ref() {
            *counts.entry(agent.as_str()).or_insert(0) += 1;
        }
    }
    let leak: Option<(&str, usize)> = counts
        .into_iter()
        .filter(|(_, n)| *n > ANTI_LEAK_HINT_THRESHOLD)
        .max_by_key(|(_, n)| *n);
    if let Some((agent, n)) = leak {
        out.push_str("\nHINT: agent '");
        out.push_str(&sanitize_value(agent));
        out.push_str("' owns ");
        out.push_str(&n.to_string());
        out.push_str(" sessions; consider ssh_disconnect_agent to bulk-cleanup");
    }
}

fn append_session_item(out: &mut String, s: &SessionEntity) {
    out.push_str(s.id.as_str());
    out.push(' ');
    out.push_str(&sanitize_value(&s.username));
    out.push('@');
    out.push_str(&sanitize_value(&format_host(s)));
    append_session_flags(out, s);
}

#[allow(
    clippy::useless_let_if_seq,
    clippy::too_many_lines,
    reason = "accumulator tracking multiple optional fields is clearer than nested if/else; restructuring to ranges hurts readability"
)]
fn append_session_flags(out: &mut String, s: &SessionEntity) {
    let show_compression = !s.compression_enabled;
    out.push_str(" [");
    let mut wrote = false;
    if let Some(agent) = s.agent_id.as_ref() {
        out.push_str("agent: ");
        out.push_str(&sanitize_value(agent.as_str()));
        wrote = true;
    }
    if let Some(name) = s.name.as_ref() {
        if wrote {
            out.push_str(", ");
        }
        out.push_str("name: ");
        out.push_str(&sanitize_value(name));
        wrote = true;
    }
    if show_compression {
        if wrote {
            out.push_str(", ");
        }
        out.push_str("compression: off");
        wrote = true;
    }
    if wrote {
        out.push_str(", ");
    }
    out.push_str(match s.healthy {
        Some(true) => "healthy",
        Some(false) => "unhealthy",
        None => "health: unknown",
    });
    out.push(']');
}

/// Render a [`DisconnectAgentOutcome`] as the v3
/// `SSH_DISCONNECT_AGENT` block.
#[must_use]
pub fn disconnect_agent_render(outcome: &DisconnectAgentOutcome) -> String {
    let mut out = String::with_capacity(96);
    out.push_str("SSH_DISCONNECT_AGENT: OK\nAGENT_ID: ");
    out.push_str(&sanitize_value(outcome.agent_id.as_str()));
    out.push_str("\nSESSIONS: ");
    out.push_str(&outcome.sessions_disconnected.to_string());
    out.push_str("\nCOMMANDS: ");
    out.push_str(&outcome.commands_cancelled.to_string());
    out
}

// ---------------------------------------------------------------------------
// v4.7 — structured_content payloads (JSON parallel to the Markdown body)
// ---------------------------------------------------------------------------

/// Compute the RFC 3339 expiry timestamp from `connected_at` plus the
/// inactivity timeout. Mirrors the markdown side so the structured
/// payload echoes the same value.
fn expires_at_iso(
    connected_at: DateTime<Utc>,
    persistent: bool,
    inactivity_timeout: Duration,
) -> Option<String> {
    if persistent {
        return None;
    }
    compute_expires_at(connected_at, inactivity_timeout).map(|d| d.to_rfc3339())
}

/// Encode a [`SessionEntity`] as a JSON object suitable for the
/// list-sessions structured payload and connect/suggest matches array.
fn session_json(s: &SessionEntity) -> Value {
    json!({
        "session_id":  s.id.as_str(),
        "host":        s.address.host(),
        "port":        s.address.port(),
        "username":    s.username,
        "agent_id":    s.agent_id.as_ref().map(AgentId::as_str),
        "name":        s.name,
        "connected_at": s.connected_at.to_rfc3339(),
        "healthy":     s.healthy,
        "compression_enabled": s.compression_enabled,
    })
}

/// Build the connect-session structured payload mirroring
/// [`connect_render`].
#[must_use]
pub fn connect_structured(outcome: &ConnectOutcome) -> Value {
    match outcome {
        ConnectOutcome::Connected {
            session,
            replaced,
            retries,
            persistent,
            inactivity_timeout,
        } => connect_connected_json(
            session,
            *replaced,
            *retries,
            *persistent,
            *inactivity_timeout,
        ),
        ConnectOutcome::Reused {
            session,
            persistent,
            inactivity_timeout,
        } => connect_reused_json(session, *persistent, *inactivity_timeout),
        ConnectOutcome::Suggested { matches } => connect_suggested_json(matches),
    }
}

fn connect_connected_json(
    session: &SessionEntity,
    replaced: usize,
    retries: u32,
    persistent: bool,
    inactivity_timeout: Duration,
) -> Value {
    json!({
        "tool":     "ssh_connect",
        "status":   "ok",
        "session_id": session.id.as_str(),
        "host":     session.address.host(),
        "port":     session.address.port(),
        "username": session.username,
        "agent_id": session.agent_id.as_ref().map(AgentId::as_str),
        "name":     session.name,
        "retry":    retries,
        "compression_enabled": session.compression_enabled,
        "persistent": persistent,
        "expires_at": expires_at_iso(session.connected_at, persistent, inactivity_timeout),
        "replaced": replaced,
        "next": [
            "ssh_exec",
            "ssh_shell_open",
            "ssh_disconnect",
        ],
    })
}

fn connect_reused_json(
    session: &SessionEntity,
    persistent: bool,
    inactivity_timeout: Duration,
) -> Value {
    json!({
        "tool":     "ssh_connect",
        "status":   "reused",
        "session_id": session.id.as_str(),
        "host":     session.address.host(),
        "port":     session.address.port(),
        "username": session.username,
        "agent_id": session.agent_id.as_ref().map(AgentId::as_str),
        "name":     session.name,
        "compression_enabled": session.compression_enabled,
        "persistent": persistent,
        "expires_at": expires_at_iso(session.connected_at, persistent, inactivity_timeout),
        "next": [
            "ssh_exec",
            "ssh_shell_open",
            "ssh_disconnect",
        ],
    })
}

fn connect_suggested_json(matches: &[SessionEntity]) -> Value {
    let entries: Vec<Value> = matches.iter().map(session_json).collect();
    json!({
        "tool":   "ssh_connect",
        "status": "suggested",
        "matches": entries,
        "count": matches.len(),
        "next": [
            "ssh_connect(session_id=<existing>)",
            "ssh_connect(reuse=\"force_new\")",
        ],
    })
}

/// Build the disconnect-session structured payload mirroring
/// [`disconnect_render`].
#[must_use]
pub fn disconnect_structured(outcome: &DisconnectOutcome) -> Value {
    json!({
        "tool":   "ssh_disconnect",
        "status": "ok",
        "session_id": outcome.session_id.as_str(),
        "commands_cancelled": outcome.commands_cancelled,
        "shells_closed":      outcome.shells_closed,
        "transfers_aborted":  outcome.transfers_aborted,
    })
}

/// Build the list-sessions structured payload mirroring
/// [`list_sessions_render`]. Empty warnings list — kept for legacy
/// callers; new code should use
/// [`sessions_warned_json`].
#[must_use]
pub fn list_sessions_structured(
    outcome: &ListSessionsOutcome,
    filter_agent: Option<&str>,
) -> Value {
    sessions_warned_json(outcome, filter_agent, &[])
}

/// Build the list-sessions structured payload mirroring
/// [`list_sessions_render`]. Adds a `warnings` array
/// echoing the in-effect leak-risk alerts.
#[must_use]
pub fn sessions_warned_json(
    outcome: &ListSessionsOutcome,
    filter_agent: Option<&str>,
    alerts: &[LeakRiskAlert],
) -> Value {
    let healthy: Vec<Value> = outcome.healthy.iter().map(session_json).collect();
    let hint = anti_leak_text(&outcome.healthy);
    let next = next_list_sessions(&outcome.healthy, hint.is_some());
    json!({
        "tool":   "ssh_sessions",
        "status": "ok",
        "agent_id_filter": filter_agent,
        "sessions": healthy,
        "count":   outcome.healthy.len(),
        "total":   outcome.total,
        "hint":    hint,
        "next":    next,
        "warnings": warnings_value(alerts),
    })
}

/// Build the grouped structured payload mirroring
/// [`sessions_summary_render`]. `count` keeps its meaning (entries in
/// `sessions`, so `0`); `total` is the pre-cap session count.
#[must_use]
pub fn sessions_summary_json(
    outcome: &ListSessionsOutcome,
    filter_agent: Option<&str>,
    alerts: &[LeakRiskAlert],
) -> Value {
    let empty = SessionCounts::default();
    let counts = outcome.counts.as_ref().unwrap_or(&empty);
    json!({
        "tool":   "ssh_sessions",
        "status": "ok",
        "agent_id_filter": filter_agent,
        "sessions": [],
        "count":   0,
        "total":   outcome.total,
        "hint":    Value::Null,
        "next":    Value::Null,
        "warnings": warnings_value(alerts),
        "counts":  session_counts_json(counts),
        "summary": true,
    })
}

fn session_counts_json(counts: &SessionCounts) -> Value {
    json!({
        "by_agent":  counts.by_agent,
        "by_host":   counts.by_host,
        "by_health": {
            "healthy":   counts.by_health.healthy,
            "unhealthy": counts.by_health.unhealthy,
            "unknown":   counts.by_health.unknown,
        },
    })
}

fn anti_leak_text(healthy: &[SessionEntity]) -> Option<String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for s in healthy {
        if let Some(agent) = s.agent_id.as_ref() {
            *counts.entry(agent.as_str()).or_insert(0) += 1;
        }
    }
    counts
        .into_iter()
        .filter(|(_, n)| *n > ANTI_LEAK_HINT_THRESHOLD)
        .max_by_key(|(_, n)| *n)
        .map(|(agent, n)| {
            format!(
                "agent '{agent}' owns {n} sessions; consider ssh_disconnect_agent to bulk-cleanup"
            )
        })
}

fn next_list_sessions(healthy: &[SessionEntity], leak: bool) -> Option<Value> {
    if healthy.is_empty() {
        return None;
    }
    let mut next: Vec<Value> = Vec::with_capacity(2);
    if leak {
        next.push(Value::String("ssh_disconnect_agent".to_string()));
    }
    next.push(Value::String("ssh_disconnect".to_string()));
    Some(Value::Array(next))
}

/// Build the disconnect-agent structured payload mirroring
/// [`disconnect_agent_render`].
#[must_use]
pub fn disconnect_agent(outcome: &DisconnectAgentOutcome) -> Value {
    json!({
        "tool":   "ssh_disconnect_agent",
        "status": "ok",
        "agent_id": outcome.agent_id.as_str(),
        "sessions_closed":    outcome.sessions_disconnected,
        "commands_cancelled": outcome.commands_cancelled,
        "shells_closed":      outcome.shells_closed,
        "transfers_aborted":  outcome.transfers_aborted,
    })
}

// ---------------------------------------------------------------------------
// v4.7-step3 — ssh_disconnect_many render helpers
// ---------------------------------------------------------------------------

/// One per-id outcome surfaced by `ssh_disconnect_many`.
#[derive(Debug, Clone)]
pub struct DisconnectManyEntry {
    /// Echoed session id.
    pub session_id: String,
    /// `Ok(())` on a successful disconnect, `Err((code, reason))`
    /// otherwise. `code` is the v4.5 wire error code already
    /// classified by the inbound layer; `reason` is the human-readable
    /// message rendered on the `REASON:` line.
    pub result: Result<(), (String, String)>,
}

impl DisconnectManyEntry {
    /// Build a successful entry.
    #[must_use]
    pub const fn ok(session_id: String) -> Self {
        Self {
            session_id,
            result: Ok(()),
        }
    }

    /// Build an error entry.
    #[must_use]
    pub const fn error(session_id: String, code: String, reason: String) -> Self {
        Self {
            session_id,
            result: Err((code, reason)),
        }
    }
}

/// Render the Markdown body for `ssh_disconnect_many`. Each entry
/// becomes one `- <session_id>: OK | ERROR [<code>] <reason>` line so
/// the response mirrors the layout of `ssh_sessions` etc.
#[must_use]
pub fn disconnect_many_render(entries: &[DisconnectManyEntry]) -> String {
    let total = entries.len();
    let disconnected = entries.iter().filter(|e| e.result.is_ok()).count();
    let failed = total.saturating_sub(disconnected);
    let mut out = String::with_capacity(96 + entries.len() * 80);
    out.push_str("SSH_DISCONNECT_MANY: OK\nDISCONNECTED: ");
    out.push_str(&disconnected.to_string());
    out.push_str("\nFAILED: ");
    out.push_str(&failed.to_string());
    for entry in entries {
        out.push_str("\n- ");
        out.push_str(&sanitize_value(&entry.session_id));
        match &entry.result {
            Ok(()) => out.push_str(": OK"),
            Err((code, reason)) => {
                out.push_str(": ERROR [");
                out.push_str(code);
                out.push_str("] ");
                out.push_str(&sanitize_value(reason));
            }
        }
    }
    out
}

/// Build the structured payload for `ssh_disconnect_many`. Mirrors the
/// per-id list rendered by [`disconnect_many_render`].
#[must_use]
pub fn disconnect_many(entries: &[DisconnectManyEntry]) -> Value {
    let total = entries.len();
    let disconnected = entries.iter().filter(|e| e.result.is_ok()).count();
    let failed = total.saturating_sub(disconnected);
    let results: Vec<Value> = entries
        .iter()
        .map(|entry| match &entry.result {
            Ok(()) => json!({
                "session_id": entry.session_id,
                "status":     "ok",
            }),
            Err((code, reason)) => json!({
                "session_id": entry.session_id,
                "status":     "error",
                "code":       code,
                "reason":     reason,
            }),
        })
        .collect();
    json!({
        "tool":   "ssh_disconnect_many",
        "status": "ok",
        "results": results,
        "disconnected": disconnected,
        "failed":       failed,
    })
}

#[cfg(test)]
mod tests {
    use super::DisconnectManyEntry;
    use super::{
        ANTI_LEAK_HINT_THRESHOLD, connect_render, disconnect_agent_render, disconnect_render,
        list_sessions_render,
    };
    use super::{
        SessionCounts, list_sessions_structured, sessions_summary_json, sessions_summary_render,
        sessions_warned_json, sessions_warned_render,
    };
    use crate::adapters::lifecycle::leak_risk_severity::LeakRiskSeverity;
    use crate::application::disconnect_agent_outcome::DisconnectAgentOutcome;
    use crate::application::disconnect_outcome::DisconnectOutcome;
    use crate::application::list_sessions_outcome::ListSessionsOutcome;
    use crate::domain::address::Address;
    use crate::domain::agent_id::AgentId;
    use crate::domain::ids::SessionId;
    use crate::infra::mcp::render::connection::ConnectOutcome;
    use crate::infra::mcp::render::connection::LeakRiskAlert;
    use crate::infra::mcp::render::connection::ResourceKind;
    use crate::infra::mcp::render::connection::SessionEntity;
    use chrono::TimeZone;
    use chrono::Utc;
    use std::time::Duration;

    fn sample_session(id: &str, agent: Option<&str>) -> SessionEntity {
        SessionEntity {
            id: SessionId::new(id.to_string()),
            name: None,
            agent_id: agent.map(|a| AgentId::new(a.to_string())),
            address: Address::new("h.example.com".to_string(), 22).expect("address"),
            username: "alice".to_string(),
            connected_at: Utc.with_ymd_and_hms(2026, 5, 3, 12, 0, 0).unwrap(),
            default_timeout: Duration::from_secs(30),
            retry_attempts: 0,
            compression_enabled: true,
            last_health_check: None,
            healthy: Some(true),
        }
    }

    #[test]
    fn disconnect_render_emits_block() {
        let m = disconnect_render(&DisconnectOutcome {
            session_id: SessionId::new("sess-abc".to_string()),
            commands_cancelled: 0,
            shells_closed: 0,
            transfers_aborted: 0,
        });
        assert_eq!(m, "SSH_DISCONNECT: OK\nSESSION_ID: sess-abc");
    }

    #[test]
    fn list_sessions_empty() {
        let outcome = ListSessionsOutcome {
            healthy: vec![],
            removed_dead: vec![],
            total: 0,
            counts: None,
        };
        let body = list_sessions_render(outcome);
        assert!(body.starts_with("SSH_SESSIONS: OK\nCOUNT: 0"));
        assert!(body.contains("NEXT: ssh_connect("));
        assert!(body.contains("sub_open uri=session://"));
    }

    // --- Feature 031/032 — summary and probe opt-ins -------------------

    fn n_100_counts() -> SessionCounts {
        let mut counts = SessionCounts {
            by_health: crate::application::list_sessions_outcome::HealthCounts {
                healthy: 70,
                unhealthy: 20,
                unknown: 10,
            },
            ..SessionCounts::default()
        };
        counts.by_agent.insert("agent-A".to_string(), 60);
        counts.by_agent.insert("agent-B".to_string(), 40);
        counts.by_host.insert("h1.example.com".to_string(), 50);
        counts.by_host.insert("h2.example.com".to_string(), 30);
        counts.by_host.insert("h3.example.com".to_string(), 20);
        counts
    }

    #[test]
    fn summary_render_groups_sessions_under_500_bytes_at_n_100() {
        let outcome = ListSessionsOutcome {
            healthy: vec![],
            removed_dead: vec![],
            total: 100,
            counts: Some(n_100_counts()),
        };
        let body = sessions_summary_render(&outcome, &[]);
        assert!(
            body.len() < 500,
            "summary reply must stay under 500 B, got {}",
            body.len()
        );
        assert!(
            body.contains("\nBY_AGENT: agent-A=60 agent-B=40\n"),
            "{body}"
        );
        assert!(
            body.contains("\nBY_HOST: h1.example.com=50 h2.example.com=30 h3.example.com=20\n"),
            "{body}"
        );
        assert!(
            body.contains("\nBY_HEALTH: healthy=70 unhealthy=20 unknown=10\n"),
            "{body}"
        );
        assert!(!body.contains("\n- "), "summary must omit entries: {body}");
        assert!(!body.contains("COUNT:"), "summary must omit COUNT: {body}");
        let json = sessions_summary_json(&outcome, None, &[]);
        let counts = &json["counts"];
        let agents: usize = counts["by_agent"]
            .as_object()
            .expect("by_agent")
            .values()
            .filter_map(serde_json::Value::as_u64)
            .map(|n| usize::try_from(n).unwrap_or(0))
            .sum();
        assert_eq!(agents, 100);
    }

    #[test]
    fn summary_render_reports_zero_for_an_empty_repository() {
        let outcome = ListSessionsOutcome {
            healthy: vec![],
            removed_dead: vec![],
            total: 0,
            counts: Some(SessionCounts::default()),
        };
        let body = sessions_summary_render(&outcome, &[]);
        assert!(
            body.starts_with(
                "SSH_SESSIONS: OK\nTOTAL: 0\nBY_AGENT:\nBY_HOST:\nBY_HEALTH: healthy=0 unhealthy=0 unknown=0\n"
            ),
            "{body}"
        );
    }

    #[test]
    fn summary_render_at_n_3_is_the_exact_block() {
        let mut counts = SessionCounts::default();
        counts.by_agent.insert("(none)".to_string(), 3);
        counts.by_host.insert("h.example.com".to_string(), 3);
        counts.by_health.healthy = 3;
        let outcome = ListSessionsOutcome {
            healthy: vec![],
            removed_dead: vec![],
            total: 3,
            counts: Some(counts),
        };
        let body = sessions_summary_render(&outcome, &[]);
        assert_eq!(
            body,
            "SSH_SESSIONS: OK\nTOTAL: 3\nBY_AGENT: (none)=3\nBY_HOST: h.example.com=3\nBY_HEALTH: healthy=3 unhealthy=0 unknown=0\nNEXT: ssh_connect(address=..., username=..., agent_id=..., reuse=auto) (then sub_open uri=session://<SESSION_ID>/health for health monitoring)"
        );
    }

    #[test]
    fn summary_render_appends_warn_lines() {
        let outcome = ListSessionsOutcome {
            healthy: vec![],
            removed_dead: vec![],
            total: 1,
            counts: Some(SessionCounts::default()),
        };
        let alerts = vec![warn_alert(ResourceKind::Shell, "leaky", 2_500)];
        let body = sessions_summary_render(&outcome, &alerts);
        assert!(
            body.contains("WARN: SUB_LEAK_RISK shell://leaky/output"),
            "{body}"
        );
        assert!(
            body.ends_with("sub_open uri=session://<SESSION_ID>/health for health monitoring)")
        );
        let warn = body.find("WARN: SUB_LEAK_RISK").expect("warn line");
        let next = body.find("NEXT: ").expect("next line");
        assert!(warn < next, "WARN must precede NEXT: {body}");
    }

    #[test]
    fn summary_json_empties_sessions_and_keeps_count_total_meanings() {
        let outcome = ListSessionsOutcome {
            healthy: vec![],
            removed_dead: vec![],
            total: 100,
            counts: Some(n_100_counts()),
        };
        let json = sessions_summary_json(&outcome, Some("agent-A"), &[]);
        assert_eq!(json["tool"], "ssh_sessions");
        assert_eq!(json["status"], "ok");
        assert_eq!(json["agent_id_filter"], "agent-A");
        assert_eq!(json["sessions"].as_array().expect("array").len(), 0);
        assert_eq!(json["count"], 0);
        assert_eq!(json["total"], 100);
        assert_eq!(json["summary"], true);
        assert_eq!(json["counts"]["by_health"]["unknown"], 10);
        assert!(json["warnings"].as_array().expect("warnings").is_empty());
    }

    #[test]
    fn probe_false_renders_unknown_health_per_entry() {
        let mut session = sample_session("s-1", None);
        session.healthy = None;
        let outcome = ListSessionsOutcome {
            healthy: vec![session],
            removed_dead: vec![],
            total: 1,
            counts: None,
        };
        let body = sessions_warned_render(outcome, &[]);
        assert!(body.contains("health: unknown"), "{body}");
        assert!(!body.contains("healthy]"), "{body}");
    }

    #[test]
    fn probe_false_render_emits_unknown_health_lines_at_n_3() {
        let mut sessions: Vec<SessionEntity> = ["s-3", "s-2", "s-1"]
            .iter()
            .map(|id| sample_session(id, None))
            .collect();
        for session in &mut sessions {
            session.healthy = None;
        }
        let outcome = ListSessionsOutcome {
            healthy: sessions,
            removed_dead: vec![],
            total: 3,
            counts: None,
        };
        let body = sessions_warned_render(outcome, &[]);
        assert_eq!(
            body,
            "SSH_SESSIONS: OK\nCOUNT: 3\n\
             - s-3 alice@h.example.com [health: unknown]\n\
             - s-2 alice@h.example.com [health: unknown]\n\
             - s-1 alice@h.example.com [health: unknown]\n\
             NEXT: sub_open uri=session://s-3/health | ssh_disconnect(session_id=s-3)"
        );
    }

    #[test]
    fn probe_false_structured_health_is_null() {
        let mut session = sample_session("s-1", None);
        session.healthy = None;
        let outcome = ListSessionsOutcome {
            healthy: vec![session],
            removed_dead: vec![],
            total: 1,
            counts: None,
        };
        let json = sessions_warned_json(&outcome, None, &[]);
        let entry = &json["sessions"][0];
        assert!(entry["healthy"].is_null(), "healthy must be null: {entry}");
        assert!(entry.get("session_id").is_some());
    }

    #[test]
    fn disconnect_agent_renders_counts() {
        let outcome = DisconnectAgentOutcome {
            agent_id: AgentId::new("alpha".to_string()),
            sessions_disconnected: 3,
            commands_cancelled: 5,
            shells_closed: 0,
            transfers_aborted: 0,
        };
        assert_eq!(
            disconnect_agent_render(&outcome),
            "SSH_DISCONNECT_AGENT: OK\nAGENT_ID: alpha\nSESSIONS: 3\nCOMMANDS: 5"
        );
    }

    // --- v4.4 LLM steering: EXPIRES_AT line ----------------------------

    #[test]
    fn connect_render_includes_expires_at_when_not_persistent() {
        let session = sample_session("sess-1", None);
        let body = connect_render(ConnectOutcome::Connected {
            session,
            replaced: 0,
            retries: 0,
            persistent: false,
            inactivity_timeout: Duration::from_secs(300),
        });
        assert!(body.contains("PERSISTENT: false"));
        // 12:00 + 300s = 12:05
        assert!(
            body.contains("EXPIRES_AT: 2026-05-03T12:05:00+00:00"),
            "body: {body}"
        );
    }

    #[test]
    fn connect_render_skips_expires_at_when_persistent() {
        let session = sample_session("sess-1", None);
        let body = connect_render(ConnectOutcome::Connected {
            session,
            replaced: 0,
            retries: 0,
            persistent: true,
            inactivity_timeout: Duration::from_secs(300),
        });
        assert!(body.contains("PERSISTENT: true"));
        assert!(
            !body.contains("EXPIRES_AT"),
            "persistent sessions must omit the EXPIRES_AT line, body: {body}"
        );
    }

    #[test]
    fn reused_render_includes_expires_at() {
        let session = sample_session("sess-2", Some("agent-X"));
        let body = connect_render(ConnectOutcome::Reused {
            session,
            persistent: false,
            inactivity_timeout: Duration::from_secs(120),
        });
        assert!(body.starts_with("SSH_CONNECT: REUSED"));
        assert!(body.contains("AGENT_ID: agent-X"));
        // 12:00 + 120s = 12:02
        assert!(
            body.contains("EXPIRES_AT: 2026-05-03T12:02:00+00:00"),
            "body: {body}"
        );
    }

    #[test]
    fn connect_render_omits_expires_at_when_inactivity_zero() {
        let session = sample_session("sess-1", None);
        let body = connect_render(ConnectOutcome::Connected {
            session,
            replaced: 0,
            retries: 0,
            persistent: false,
            inactivity_timeout: Duration::ZERO,
        });
        assert!(body.contains("PERSISTENT: false"));
        assert!(!body.contains("EXPIRES_AT"));
    }

    // --- v4.4 LLM steering: anti-leak HINT -----------------------------

    #[test]
    fn list_sessions_emits_anti_leak_hint_above_threshold() {
        let healthy: Vec<SessionEntity> = (0..=ANTI_LEAK_HINT_THRESHOLD)
            .map(|i| sample_session(&format!("s-{i}"), Some("agent-spammer")))
            .collect();
        let total = healthy.len();
        let outcome = ListSessionsOutcome {
            healthy,
            removed_dead: vec![],
            total,
            counts: None,
        };
        let body = list_sessions_render(outcome);
        assert!(
            body.contains("HINT: agent 'agent-spammer' owns 6 sessions"),
            "body: {body}"
        );
        assert!(body.contains("ssh_disconnect_agent"), "body: {body}");
    }

    #[test]
    fn list_sessions_omits_hint_at_or_below_threshold() {
        let healthy: Vec<SessionEntity> = (0..ANTI_LEAK_HINT_THRESHOLD)
            .map(|i| sample_session(&format!("s-{i}"), Some("agent-okay")))
            .collect();
        let total = healthy.len();
        let outcome = ListSessionsOutcome {
            healthy,
            removed_dead: vec![],
            total,
            counts: None,
        };
        let body = list_sessions_render(outcome);
        assert!(
            !body.contains("HINT:"),
            "agents at or below threshold must not trigger the leak hint, body: {body}"
        );
    }

    #[test]
    fn list_sessions_omits_hint_when_sessions_have_no_agent() {
        let healthy: Vec<SessionEntity> = (0..=ANTI_LEAK_HINT_THRESHOLD)
            .map(|i| sample_session(&format!("s-{i}"), None))
            .collect();
        let total = healthy.len();
        let outcome = ListSessionsOutcome {
            healthy,
            removed_dead: vec![],
            total,
            counts: None,
        };
        let body = list_sessions_render(outcome);
        assert!(!body.contains("HINT:"), "body: {body}");
    }

    // ---------- v4.7-step3 ssh_disconnect_many render tests -----------

    #[test]
    fn disconnect_many_render_emits_per_id_block() {
        let entries = vec![
            DisconnectManyEntry::ok("sess-a".to_string()),
            DisconnectManyEntry::error(
                "sess-b".to_string(),
                "SESSION_NOT_FOUND".to_string(),
                "no active SSH session with the given ID".to_string(),
            ),
            DisconnectManyEntry::ok("sess-c".to_string()),
        ];
        let body = super::disconnect_many_render(&entries);
        assert!(body.starts_with("SSH_DISCONNECT_MANY: OK"));
        assert!(body.contains("DISCONNECTED: 2"));
        assert!(body.contains("FAILED: 1"));
        assert!(body.contains("- sess-a: OK"));
        assert!(body.contains("- sess-b: ERROR [SESSION_NOT_FOUND] no active SSH"));
        assert!(body.contains("- sess-c: OK"));
    }

    #[test]
    fn disconnect_many_mirrors_render() {
        let entries = vec![
            DisconnectManyEntry::ok("sess-a".to_string()),
            DisconnectManyEntry::error(
                "sess-b".to_string(),
                "TRANSPORT_ERROR".to_string(),
                "kaput".to_string(),
            ),
        ];
        let json = super::disconnect_many(&entries);
        assert_eq!(json["tool"], "ssh_disconnect_many");
        assert_eq!(json["status"], "ok");
        assert_eq!(json["disconnected"], 1);
        assert_eq!(json["failed"], 1);
        let arr = json["results"].as_array().expect("results array");
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0]["session_id"], "sess-a");
        assert_eq!(arr[0]["status"], "ok");
        assert_eq!(arr[1]["session_id"], "sess-b");
        assert_eq!(arr[1]["status"], "error");
        assert_eq!(arr[1]["code"], "TRANSPORT_ERROR");
        assert_eq!(arr[1]["reason"], "kaput");
    }

    // -- v5 Phase 3 — SUB_LEAK_RISK warnings -----------------------------

    fn warn_alert(kind: ResourceKind, id: &str, age_ms: u64) -> LeakRiskAlert {
        LeakRiskAlert {
            kind,
            resource_id: id.to_string(),
            age_ms,
            severity: LeakRiskSeverity::Warn,
        }
    }

    #[test]
    fn list_sessions_render_appends_warn_line_for_each_alert() {
        let healthy = vec![sample_session("s-1", Some("agent-A"))];
        let outcome = ListSessionsOutcome {
            healthy: healthy.clone(),
            removed_dead: vec![],
            total: 1,
            counts: None,
        };
        let alerts = vec![
            warn_alert(ResourceKind::Shell, "leaky-shell", 2_500),
            warn_alert(ResourceKind::Command, "leaky-cmd", 5_000),
        ];
        let body = sessions_warned_render(outcome, &alerts);
        assert!(
            body.contains(
                "WARN: SUB_LEAK_RISK shell://leaky-shell/output age_ms=2500 severity=warn"
            ),
            "missing shell warning, body: {body}"
        );
        assert!(
            body.contains(
                "WARN: SUB_LEAK_RISK command://leaky-cmd/output age_ms=5000 severity=warn"
            ),
            "missing command warning, body: {body}"
        );
    }

    #[test]
    fn list_sessions_render_emits_no_warn_lines_when_alerts_empty() {
        let outcome = ListSessionsOutcome {
            healthy: vec![sample_session("s-1", None)],
            removed_dead: vec![],
            total: 1,
            counts: None,
        };
        let body = sessions_warned_render(outcome, &[]);
        assert!(
            !body.contains("WARN: SUB_LEAK_RISK"),
            "must not emit WARN lines when alerts list is empty, body: {body}"
        );
    }

    #[test]
    fn list_sessions_structured_includes_empty_warnings_array() {
        let outcome = ListSessionsOutcome {
            healthy: vec![sample_session("s-1", None)],
            removed_dead: vec![],
            total: 1,
            counts: None,
        };
        let json = list_sessions_structured(&outcome, None);
        let arr = json["warnings"].as_array().expect("warnings array");
        assert!(
            arr.is_empty(),
            "default render must emit empty warnings array"
        );
    }

    #[test]
    fn sessions_warned_json_mirrors_render() {
        let outcome = ListSessionsOutcome {
            healthy: vec![sample_session("s-1", None)],
            removed_dead: vec![],
            total: 1,
            counts: None,
        };
        let alerts = vec![warn_alert(ResourceKind::Shell, "leaky", 3_500)];
        let json = sessions_warned_json(&outcome, None, &alerts);
        let warnings = json["warnings"].as_array().expect("warnings array");
        assert_eq!(warnings.len(), 1);
        let entry = &warnings[0];
        assert_eq!(entry["code"], "SUB_LEAK_RISK");
        assert_eq!(entry["resource"], "shell://leaky/output");
        assert_eq!(entry["age_ms"], 3_500);
        assert_eq!(entry["severity"], "warn");
        assert!(entry["msg"].as_str().expect("msg").contains("shell leaky"));
    }

    #[test]
    fn sessions_warned_render_handles_kill_severity() {
        let outcome = ListSessionsOutcome {
            healthy: vec![],
            removed_dead: vec![],
            total: 0,
            counts: None,
        };
        let alerts = vec![LeakRiskAlert {
            kind: ResourceKind::Shell,
            resource_id: "deadbeef".to_string(),
            age_ms: 30_000,
            severity: LeakRiskSeverity::Kill,
        }];
        let body = sessions_warned_render(outcome, &alerts);
        assert!(
            body.contains("severity=kill"),
            "kill severity must be reflected in WARN line, body: {body}"
        );
        assert!(
            body.contains("shell://deadbeef/output"),
            "uri must be canonical, body: {body}"
        );
    }

    #[test]
    fn sessions_warned_render_only_alerts_no_sessions() {
        // Edge case: empty session list but watcher flagged a resource
        // (e.g. a leaky command on a session that was just disconnected).
        // The render should still emit the WARN line.
        let outcome = ListSessionsOutcome {
            healthy: vec![],
            removed_dead: vec![],
            total: 0,
            counts: None,
        };
        let alerts = vec![warn_alert(ResourceKind::Transfer, "stuck", 4_000)];
        let body = sessions_warned_render(outcome, &alerts);
        assert!(
            body.contains("transfer://stuck/progress"),
            "WARN line must surface even when sessions list is empty, body: {body}"
        );
    }
}
