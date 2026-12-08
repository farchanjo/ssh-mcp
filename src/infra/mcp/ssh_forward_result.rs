//! `ssh_forward` payload — TCP port-forward `OK` snapshot. Only emitted when the `port_forward` feature is enabled.

#[cfg(feature = "port_forward")]
use schemars::JsonSchema;
#[cfg(feature = "port_forward")]
use serde::Serialize;
/// `ssh_forward` payload — TCP port-forward `OK` snapshot. Only emitted
/// when the `port_forward` Cargo feature is enabled.
#[cfg(feature = "port_forward")]
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SshForwardResult {
    /// Discriminator: always `"ssh_forward"`.
    pub tool: String,
    /// Always `"ok"` on the success path.
    pub status: String,
    /// Newly-minted forward id.
    pub forward_id: String,
    /// Owning session.
    pub session_id: String,
    /// Local listener address (e.g. `"0.0.0.0:8080"`).
    pub local: String,
    /// Remote endpoint (e.g. `"example.com:3306"`).
    pub remote: String,
    /// Always `true` on the success path; the value is included so the
    /// schema documents the field shape.
    ///
    /// Type: boolean (JSON `true` or `false` — NOT the strings `"true"`/`"false"`).
    pub active: bool,
    /// Successor tool calls advertised to the LLM.
    pub next: Vec<String>,
}
