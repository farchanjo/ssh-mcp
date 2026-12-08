//! Snapshot of a single subscription record returned by the registry.

use crate::domain::peer_id::PeerId;
use crate::ports::resource_kind::ResourceKind;

/// Snapshot of a single subscription record returned by the registry.
#[derive(Debug, Clone)]
pub struct SubscriberSnapshot {
    /// Stable peer identifier.
    pub peer_id: PeerId,
    /// Subscribed URI (e.g. `shell://abc/output`).
    pub uri: String,
    /// Resource scheme.
    pub kind: ResourceKind,
    /// Resource id portion of the URI.
    pub resource_id: String,
}

#[cfg(test)]
mod tests {
    use super::SubscriberSnapshot;
    use crate::ports::resource_kind::ResourceKind;
    use crate::ports::subscriber_snapshot::PeerId;

    #[test]
    fn snapshot_struct_round_trip() {
        let snap = SubscriberSnapshot {
            peer_id: PeerId::new("p".to_string()),
            uri: "shell://abc/output".to_string(),
            kind: ResourceKind::Shell,
            resource_id: "abc".to_string(),
        };
        assert_eq!(snap.peer_id.as_str(), "p");
        assert_eq!(snap.kind, ResourceKind::Shell);
    }
}
