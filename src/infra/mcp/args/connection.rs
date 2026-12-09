//! Connection-domain argument types.
//!
//! Mirrors v3 `src/mcp/tools/connection.rs::Ssh*Args` exactly so existing
//! MCP clients see the same JSON schema after the v4 swap.
use crate::domain::policy::ReusePolicy as DomainReusePolicy;
use crate::infra::mcp::args::ssh_connect_args::SshConnectArgs;
use schemars::JsonSchema;
use schemars::generate::SchemaSettings;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;

/// JSON object shape the MCP tool descriptor expects.
type JsonObject = serde_json::Map<String, Value>;

/// Reuse policy applied by `ssh_connect` when an existing session shares
/// the same `(host, port, username)` identity triple.
///
/// In v2.0.1 this was an `Option<String>` accepting
/// `"suggest"|"auto"|"force_new"`, which made typos a silent failure
/// path. v3.0 promoted it to a tagged enum rendered into the JSON schema
/// so MCP clients see the valid values; v4 keeps the surface unchanged
/// and maps it onto the domain [`crate::domain::policy::ReusePolicy`] at
/// the use case boundary.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReusePolicy {
    /// Default. Return a `SUGGESTED` response listing the matching
    /// session(s) without connecting. The LLM picks an existing
    /// `SESSION_ID` or retries with `force_new`.
    #[default]
    Suggest,
    /// Reuse the most recent healthy match and return `REUSED`.
    /// Unhealthy matches are still disconnected and counted as
    /// `REPLACED`.
    Auto,
    /// Skip the lookup entirely and create a fresh connection. Existing
    /// matches are left untouched.
    ForceNew,
}

impl ReusePolicy {
    /// Translate the wire enum into the domain [`DomainReusePolicy`].
    #[must_use]
    pub const fn into_domain(self) -> DomainReusePolicy {
        match self {
            Self::Suggest => DomainReusePolicy::Suggest,
            Self::Auto => DomainReusePolicy::Auto,
            Self::ForceNew => DomainReusePolicy::ForceNew,
        }
    }
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "serde requires the fn return type to match the field type Option<T>"
)]
const fn default_max_items() -> Option<usize> {
    Some(500)
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "serde requires the fn return type to match the field type Option<T>"
)]
const fn default_summary() -> Option<bool> {
    Some(true)
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "serde requires the fn return type to match the field type Option<T>"
)]
const fn default_probe() -> Option<bool> {
    Some(true)
}

/// Tool-input schema for `ssh_connect` with every subschema inlined.
///
/// Hosts that project MCP schemas onto a narrower dialect may forward only
/// `type`/`properties`/`required` and drop `$defs`. A `$ref` then dangles, the
/// model loses the enum branch and emits the value unquoted (`"reuse": auto`),
/// and hosts that cannot parse the arguments fall back to `{}`.
#[must_use]
pub fn connect_input_schema() -> Arc<JsonObject> {
    let settings =
        SchemaSettings::draft2020_12().with(|settings| settings.inline_subschemas = true);
    let schema = settings
        .into_generator()
        .into_root_schema_for::<SshConnectArgs>();
    let object = match serde_json::to_value(schema) {
        Ok(Value::Object(object)) => object,
        Ok(
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_),
        )
        | Err(_) => JsonObject::new(),
    };
    Arc::new(object)
}

/// Arguments for the `ssh_sessions` MCP tool.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct SshSessionsArgs {
    /// `AGENT_ID` returned from `ssh_connect`. Optional filter; when
    /// omitted returns sessions from every agent on this server.
    pub agent_id: Option<String>,

    /// Maximum entries returned. Default: 500. Cap: 10000. Env:
    /// `SSH_MCP_LIST_MAX_ITEMS` / `SSH_MCP_LIST_MAX_ITEMS_CAP`.
    #[schemars(default = "default_max_items")]
    pub max_items: Option<usize>,

    /// Return a bounded grouped summary (total plus counts by agent, host
    /// and health) instead of the per-session entries. Default: true.
    /// Pass `false` when entry identity or per-entry fields (`SESSION_ID`,
    /// host, health) are needed; the detail reply is O(N) over sessions
    /// while the summary is bounded by the number of groups.
    #[schemars(default = "default_summary")]
    pub summary: Option<bool>,

    /// Run the per-session health probe before listing. When false, every
    /// session is reported with health unknown and dead sessions are not
    /// purged. Default: true.
    #[schemars(default = "default_probe")]
    pub probe: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::{ReusePolicy, SshSessionsArgs};
    use crate::infra::mcp::args::connection::DomainReusePolicy;
    use crate::infra::mcp::args::execute::SshCommandsArgs;
    use crate::infra::mcp::args::serial_list_open_args::SerialListOpenArgs;
    use crate::infra::mcp::args::serial_list_ports_args::SerialListPortsArgs;
    use crate::infra::mcp::args::ssh_connect_args::SshConnectArgs;
    use crate::infra::mcp::args::ssh_disconnect_many_args::SshDisconnectManyArgs;
    use crate::infra::mcp::args::sub_list_args::SubListArgs;
    use schemars::schema_for;
    use serde_json::Value;

    #[test]
    fn reuse_policy_serde_round_trip() {
        let raw = serde_json::json!("auto");
        let policy: ReusePolicy = serde_json::from_value(raw).expect("parse");
        assert_eq!(policy, ReusePolicy::Auto);
    }

    #[test]
    fn reuse_policy_into_domain_maps_each_variant() {
        assert_eq!(
            ReusePolicy::Suggest.into_domain(),
            DomainReusePolicy::Suggest
        );
        assert_eq!(ReusePolicy::Auto.into_domain(), DomainReusePolicy::Auto);
        assert_eq!(
            ReusePolicy::ForceNew.into_domain(),
            DomainReusePolicy::ForceNew
        );
    }

    #[test]
    fn reuse_policy_default_is_suggest() {
        assert_eq!(ReusePolicy::default(), ReusePolicy::Suggest);
    }

    /// Pull the `default` keyword from a generated property schema.
    ///
    /// Walks the JSON Schema 2020-12 shape produced by `schemars 1.2`:
    /// `{ "properties": { "<field>": { "default": <value>, ... } } }`.
    /// Returns `None` when any step misses so the test asserts on the
    /// presence/absence path explicitly instead of unwrapping mid-walk.
    fn property_default<'a>(schema_json: &'a Value, field: &str) -> Option<&'a Value> {
        let property = schema_json.get("properties")?.get(field)?;
        property.get("default")
    }

    #[test]
    fn ssh_connect_schema_emits_documented_defaults() {
        let schema = schema_for!(SshConnectArgs);
        let schema_json = serde_json::to_value(&schema).expect("schema -> json");

        // Defaults documented on the doc-comment must reach the
        // JSON Schema `default` keyword so smaller LLMs that read
        // the schema mechanically (rather than the description) can
        // see them.
        assert_eq!(
            property_default(&schema_json, "timeout_secs"),
            Some(&Value::from(30_u64)),
            "timeout_secs default missing in schema; full schema = {schema_json}"
        );
        assert_eq!(
            property_default(&schema_json, "max_retries"),
            Some(&Value::from(3_u32))
        );
        assert_eq!(
            property_default(&schema_json, "retry_delay_ms"),
            Some(&Value::from(1000_u64))
        );
        assert_eq!(
            property_default(&schema_json, "compress"),
            Some(&Value::Bool(true))
        );
        assert_eq!(
            property_default(&schema_json, "persistent"),
            Some(&Value::Bool(false))
        );

        // Fields without a documented default must NOT carry one.
        assert!(
            property_default(&schema_json, "session_id").is_none(),
            "session_id has no documented default but schema emitted one"
        );
        assert!(property_default(&schema_json, "name").is_none());
        assert!(property_default(&schema_json, "agent_id").is_none());
    }

    /// MCP hosts that project tool schemas onto a narrower dialect may forward
    /// only `type`/`properties`/`required`. A `$ref` into `$defs` then dangles,
    /// the model loses the enum values, and hosts that fail to parse the
    /// emitted arguments fall back to an empty object.
    #[test]
    fn ssh_connect_schema_is_self_contained() {
        let schema_json = Value::Object((*super::connect_input_schema()).clone());
        let rendered = schema_json.to_string();
        assert!(
            !rendered.contains("$ref"),
            "ssh_connect schema must not $ref; full schema = {schema_json}"
        );
        assert!(
            !rendered.contains("$defs"),
            "ssh_connect schema must not carry $defs; full schema = {schema_json}"
        );

        let reuse = schema_json
            .get("properties")
            .and_then(|properties| properties.get("reuse"))
            .expect("reuse property present");
        let variants = reuse
            .get("anyOf")
            .and_then(Value::as_array)
            .expect("reuse keeps its null branch");
        let enum_values: Vec<&str> = variants
            .iter()
            .filter_map(|variant| variant.get("oneOf"))
            .flat_map(|branches| branches.as_array().into_iter().flatten())
            .filter_map(|branch| branch.get("const").and_then(Value::as_str))
            .collect();
        assert_eq!(enum_values, ["suggest", "auto", "force_new"]);
    }

    #[test]
    fn ssh_list_sessions_schema_emits_max_items_default() {
        let schema = schema_for!(SshSessionsArgs);
        let schema_json = serde_json::to_value(&schema).expect("schema -> json");
        assert_eq!(
            property_default(&schema_json, "max_items"),
            Some(&Value::from(500_usize))
        );
        assert!(property_default(&schema_json, "agent_id").is_none());
    }

    #[test]
    fn ssh_list_sessions_schema_emits_flag_defaults() {
        let schema = schema_for!(SshSessionsArgs);
        let schema_json = serde_json::to_value(&schema).expect("schema -> json");
        assert_eq!(
            property_default(&schema_json, "summary"),
            Some(&Value::from(true))
        );
        assert_eq!(
            property_default(&schema_json, "probe"),
            Some(&Value::from(true))
        );
    }

    #[test]
    fn summary_defaults_to_true_on_all_five_args() {
        let sessions = serde_json::to_value(schema_for!(SshSessionsArgs)).expect("sessions");
        let commands = serde_json::to_value(schema_for!(SshCommandsArgs)).expect("commands");
        let subs = serde_json::to_value(schema_for!(SubListArgs)).expect("subs");
        let ports = serde_json::to_value(schema_for!(SerialListPortsArgs)).expect("ports");
        let open = serde_json::to_value(schema_for!(SerialListOpenArgs)).expect("open");
        for (tool, schema_json) in [
            ("ssh_sessions", &sessions),
            ("ssh_commands", &commands),
            ("sub_list", &subs),
            ("serial_scan", &ports),
            ("serial_active", &open),
        ] {
            assert_eq!(
                property_default(schema_json, "summary"),
                Some(&Value::Bool(true)),
                "{tool} must default summary to true"
            );
        }
    }

    #[test]
    fn ssh_disconnect_many_args_round_trip() {
        let raw = serde_json::json!({
            "session_ids": ["sess-1", "sess-2", "sess-3"],
        });
        let parsed: SshDisconnectManyArgs = serde_json::from_value(raw).expect("parse");
        assert_eq!(parsed.session_ids.len(), 3);
        assert_eq!(parsed.session_ids[0], "sess-1");
    }
}
