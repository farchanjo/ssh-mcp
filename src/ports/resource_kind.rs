//! Resource scheme handled by the subscription registry.

/// Resource scheme handled by the registry. Mirrors the v3
/// [`crate::adapters::subscription::legacy::ResourceKind`] but lives in the port layer
/// to avoid leaking adapter types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceKind {
    /// `shell://<id>/output`
    Shell,
    /// `command://<id>/output`
    Command,
    /// `transfer://<id>/progress`
    Transfer,
    /// `session://<id>/health`
    Session,
    /// `forward://<id>/events`
    Forward,
    /// `serial://<id>/output` — UART / TTY / COM serial-port output
    /// (v5.2; ADR 0009).
    Serial,
    /// `rsync://<id>/progress` — rsync hybrid-transport sync progress
    /// (v7.0; ADR 0011).
    Rsync,
}

impl ResourceKind {
    /// Number of resource kinds, i.e. the length of a per-kind array.
    pub const COUNT: usize = 7;

    /// Dense array index for this kind.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Shell => 0,
            Self::Command => 1,
            Self::Transfer => 2,
            Self::Session => 3,
            Self::Forward => 4,
            Self::Serial => 5,
            Self::Rsync => 6,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::adapters::subscription::legacy::ResourceKind;

    #[test]
    fn resource_kind_is_hashable() {
        let mut set = std::collections::HashSet::new();
        set.insert(ResourceKind::Shell);
        set.insert(ResourceKind::Shell);
        set.insert(ResourceKind::Command);
        assert_eq!(set.len(), 2);
    }

    #[test]
    fn resource_kind_index_is_dense_and_unique() {
        let kinds = [
            ResourceKind::Shell,
            ResourceKind::Command,
            ResourceKind::Transfer,
            ResourceKind::Session,
            ResourceKind::Forward,
            ResourceKind::Serial,
            ResourceKind::Rsync,
        ];
        let mut seen = [false; ResourceKind::COUNT];
        for kind in kinds {
            let index = kind.index();
            assert!(index < ResourceKind::COUNT, "index out of range");
            assert!(!seen[index], "duplicate index {index}");
            seen[index] = true;
        }
        assert_eq!(kinds.len(), ResourceKind::COUNT);
        assert!(seen.iter().all(|slot| *slot));
    }
}
