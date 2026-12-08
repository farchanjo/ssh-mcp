//! Argument types for the v5 Phase 3 `ssh_sub_*` subscription tools.
//!
//! These tools manage per-`SubId` lanes (Channel Mux v5 Phase 2) — open
//! / close / pause / resume / filter / replay / list / stats — plus a
//! daemon-wide stats snapshot. The args layer mirrors the existing
//! `connection.rs` / `execute.rs` style: every optional knob carries a
//! `#[schemars(default = "...")]` so smaller LLMs can read the schema
//! and pick reasonable values.

// ---- defaults ---------------------------------------------------------
use crate::domain::lag_policy::LagPolicy;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[expect(
    clippy::unnecessary_wraps,
    reason = "serde requires the fn return type to match the field type Option<T>"
)]
const fn default_lifetime_kind() -> Option<LifetimeKind> {
    Some(LifetimeKind::Manual)
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "serde requires the fn return type to match the field type Option<T>"
)]
const fn default_grace_ms() -> Option<u32> {
    Some(2_000)
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "serde requires the fn return type to match the field type Option<T>"
)]
const fn default_lag_policy() -> Option<LagPolicy> {
    Some(LagPolicy::Snapshot)
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "serde requires the fn return type to match the field type Option<T>"
)]
const fn default_replay_cursor() -> Option<u64> {
    Some(0)
}

// ---- shared enums -----------------------------------------------------

/// Lifetime selector exposed on the wire surface. Translates into a
/// [`crate::domain::subscription_lifetime::SubscriptionLifetime`] inside the use
/// case once the optional `grace_ms` / `ttl_secs` is folded in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LifetimeKind {
    /// Lane stays open until explicit unsubscribe (default).
    Manual,
    /// Auto-close after `grace_ms` of consumer inactivity.
    AutoClose,
    /// Hard cap on lane lifetime regardless of activity.
    Lease,
}

// ---- argument structs -------------------------------------------------

/// Arguments for the `sub_open` MCP tool.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SubOpenArgs {
    /// Resource URI (e.g. `shell://<id>/output`, `command://<id>/output`).
    pub uri: String,

    /// Lifetime kind. Default: `manual`.
    #[schemars(default = "default_lifetime_kind")]
    pub lifetime: Option<LifetimeKind>,

    /// Grace window in ms — only honoured when `lifetime=auto_close`.
    /// Default: 2000.
    #[schemars(default = "default_grace_ms")]
    pub grace_ms: Option<u32>,

    /// TTL in seconds — only honoured when `lifetime=lease`.
    pub ttl_secs: Option<u32>,

    /// Lag policy applied when the lane mpsc fills. Default: `snapshot`.
    #[schemars(default = "default_lag_policy")]
    pub lag_policy: Option<LagPolicy>,

    /// Optional regex filter compiled at subscribe time. Empty / absent
    /// means no filter.
    pub filter: Option<String>,

    /// ADR 0012 phase 5 -- request inline-push delivery.
    ///
    /// When `true` AND the client advertised the
    /// `experimental.ssh_inline_push` capability at `initialize`, the
    /// server delivers coalesced bytes inline via the custom
    /// `notifications/ssh/output` method ON TOP OF the legacy
    /// `notifications/resources/updated` debouncer cadence.
    ///
    /// Default `false` -- every v7.0.x host sees byte-identical wires.
    /// When `true` but the capability was not echoed, the server
    /// downgrades the lane silently and emits a
    /// `HINT: RECOMMENDED:` line on the `sub_open` response.
    #[serde(default)]
    pub inline_push: bool,
}

/// Arguments for the `sub_replay` MCP tool.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SubReplayArgs {
    /// `SUB_ID` returned from `sub_open` — the lane to replay.
    pub sub_id: String,

    /// Cursor (byte offset) to replay from. Default: 0 — replays from
    /// the start of the available ring-buffer window.
    #[schemars(default = "default_replay_cursor")]
    pub from_cursor: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::{LifetimeKind, SubOpenArgs, SubReplayArgs};
    use crate::infra::mcp::args::sub_close_args::SubCloseArgs;
    use crate::infra::mcp::args::sub_filter_args::SubFilterArgs;
    use crate::infra::mcp::args::sub_list_args::SubListArgs;
    use crate::infra::mcp::args::sub_pause_args::SubPauseArgs;
    use crate::infra::mcp::args::sub_resume_args::SubResumeArgs;
    use crate::infra::mcp::args::sub_stats_all_args::SubStatsAllArgs;
    use crate::infra::mcp::args::sub_stats_args::SubStatsArgs;
    use schemars::schema_for;
    use serde_json::Value;
    use serde_json::json;

    fn property_default<'a>(schema_json: &'a Value, field: &str) -> Option<&'a Value> {
        schema_json.get("properties")?.get(field)?.get("default")
    }

    #[test]
    fn lifetime_kind_serde_round_trip() {
        for (variant, wire) in [
            (LifetimeKind::Manual, "\"manual\""),
            (LifetimeKind::AutoClose, "\"auto_close\""),
            (LifetimeKind::Lease, "\"lease\""),
        ] {
            let parsed: LifetimeKind = serde_json::from_str(wire).expect("parse");
            assert_eq!(parsed, variant);
        }
    }

    #[test]
    fn ssh_subscribe_args_emits_documented_defaults() {
        // schemars 1.x folds `Option<EnumByRef>` defaults onto the
        // referenced subschema rather than the property; for the
        // numeric/string-typed fields the default lands directly on
        // the property. This test asserts the latter (numeric grace_ms)
        // and the schema's mere existence for the enum-typed fields.
        let schema = schema_for!(SubOpenArgs);
        let json = serde_json::to_value(&schema).expect("schema -> json");
        assert_eq!(
            property_default(&json, "grace_ms"),
            Some(&Value::from(2_000_u64))
        );
        // Enum-typed fields still appear as properties with a $ref.
        assert!(
            json.get("properties")
                .and_then(|p| p.get("lifetime"))
                .is_some()
        );
        assert!(
            json.get("properties")
                .and_then(|p| p.get("lag_policy"))
                .is_some()
        );
    }

    #[test]
    fn ssh_subscribe_args_parse_minimal_payload() {
        let v = json!({"uri": "shell://x/output"});
        let parsed: SubOpenArgs = serde_json::from_value(v).expect("parse");
        assert_eq!(parsed.uri, "shell://x/output");
    }

    #[test]
    fn ssh_unsubscribe_args_round_trip() {
        let v = json!({"sub_id": "019028a3"});
        let parsed: SubCloseArgs = serde_json::from_value(v).expect("parse");
        assert_eq!(parsed.sub_id, "019028a3");
    }

    #[test]
    fn ssh_sub_pause_resume_filter_replay_args_parse() {
        let _: SubPauseArgs = serde_json::from_value(json!({"sub_id": "x"})).expect("pause");
        let _: SubResumeArgs = serde_json::from_value(json!({"sub_id": "x"})).expect("resume");
        let f: SubFilterArgs =
            serde_json::from_value(json!({"sub_id": "x", "regex": "ERR.*"})).expect("filter");
        assert_eq!(f.regex, "ERR.*");
        let r: SubReplayArgs =
            serde_json::from_value(json!({"sub_id": "x", "from_cursor": 42})).expect("replay");
        assert_eq!(r.from_cursor, Some(42));
    }

    #[test]
    fn ssh_sub_list_args_accept_empty_payload() {
        let parsed: SubListArgs = serde_json::from_value(json!({})).expect("parse");
        assert!(parsed.uri_prefix.is_none());
        assert!(parsed.peer_id.is_none());
    }

    #[test]
    fn ssh_sub_stats_args_parse() {
        let v = json!({"sub_id": "abc"});
        let parsed: SubStatsArgs = serde_json::from_value(v).expect("parse");
        assert_eq!(parsed.sub_id, "abc");
    }

    #[test]
    fn ssh_daemon_stats_args_round_trip_empty() {
        let v = json!({});
        let _: SubStatsAllArgs = serde_json::from_value(v).expect("parse");
        let v2 = SubStatsAllArgs::default();
        let _ = format!("{v2:?}");
    }

    #[test]
    fn ssh_sub_replay_default_cursor_is_zero() {
        let schema = schema_for!(SubReplayArgs);
        let json = serde_json::to_value(&schema).expect("schema -> json");
        assert_eq!(
            property_default(&json, "from_cursor"),
            Some(&Value::from(0_u64))
        );
    }

    #[test]
    fn ssh_subscribe_args_round_trip_with_full_payload() {
        let v = json!({
            "uri": "shell://x/output",
            "lifetime": "auto_close",
            "grace_ms": 5000,
            "ttl_secs": 60,
            "lag_policy": "drop_oldest",
            "filter": "ERR.*"
        });
        let parsed: SubOpenArgs = serde_json::from_value(v).expect("parse");
        assert_eq!(parsed.uri, "shell://x/output");
        assert_eq!(parsed.lifetime, Some(LifetimeKind::AutoClose));
        assert_eq!(parsed.grace_ms, Some(5_000));
        assert_eq!(parsed.ttl_secs, Some(60));
        assert_eq!(parsed.filter.as_deref(), Some("ERR.*"));
    }

    #[test]
    fn ssh_sub_filter_args_accept_empty_regex() {
        // Empty regex clears the filter — the args struct accepts it.
        let v = json!({"sub_id": "x", "regex": ""});
        let parsed: SubFilterArgs = serde_json::from_value(v).expect("parse");
        assert!(parsed.regex.is_empty());
    }

    #[test]
    fn ssh_sub_replay_args_negative_cursor_is_rejected() {
        // u64 deserialisation rejects negative values via serde.
        let v = json!({"sub_id": "x", "from_cursor": -1});
        assert!(serde_json::from_value::<SubReplayArgs>(v).is_err());
    }

    #[test]
    fn ssh_subscribe_args_rejects_unknown_lifetime() {
        let v = json!({"uri": "shell://x/output", "lifetime": "forever"});
        assert!(serde_json::from_value::<SubOpenArgs>(v).is_err());
    }

    #[test]
    fn ssh_subscribe_args_rejects_unknown_lag_policy() {
        let v = json!({"uri": "shell://x/output", "lag_policy": "nope"});
        assert!(serde_json::from_value::<SubOpenArgs>(v).is_err());
    }

    #[test]
    fn ssh_sub_list_args_round_trip_with_both_filters() {
        let v = json!({"uri_prefix": "shell://", "peer_id": "p-1"});
        let parsed: SubListArgs = serde_json::from_value(v).expect("parse");
        assert_eq!(parsed.uri_prefix.as_deref(), Some("shell://"));
        assert_eq!(parsed.peer_id.as_deref(), Some("p-1"));
    }

    #[test]
    fn lifetime_kind_is_copy() {
        let k = LifetimeKind::Manual;
        let twin = k;
        assert_eq!(k, twin);
    }
}
