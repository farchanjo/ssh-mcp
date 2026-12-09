//! Inbound DTO for `sub_list`.

/// Inbound DTO for `sub_list`.
#[derive(Debug, Clone, Default)]
pub struct ListSubsRequest {
    /// Optional URI prefix filter (e.g. `shell://`).
    pub uri_prefix: Option<String>,
    /// Optional peer-id filter (currently a no-op — Phase 3 lanes are
    /// not peer-keyed; reserved for future wiring).
    pub peer_id: Option<String>,
    /// Return a bounded grouped count with no lane entries.
    pub summary: bool,
}
