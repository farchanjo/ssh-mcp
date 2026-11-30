//! Resource-end port for application callers.
//!
//! Adapters reach the resource-end operation through
//! [`crate::ports::notifier::ProducerForwarder`]. Application use cases
//! must not name the concrete registry, so they take this sync, dyn-safe
//! sink instead and composition installs the implementation.

use std::fmt;

use crate::ports::subscriber_registry::ResourceKind;

/// Sync, dyn-safe hook that ends one resource.
///
/// [`end`](Self::end) runs the full resource-end operation: one final
/// broadcast when a window is pending, close of every bound lane, drop of
/// every peer subscription, stop of the debouncer and removal of every
/// per-resource entry. [`terminal`](Self::terminal) additionally emits one
/// terminal sequence and poke first, for resources whose terminal state is
/// an event (`rsync://`, `session://`).
///
/// Implementations are best-effort and idempotent, and must not block.
pub trait ResourceEndSink: fmt::Debug + Send + Sync + 'static {
    /// End the resource `(kind, id)`.
    fn end(&self, kind: ResourceKind, id: &str);

    /// End a terminal resource: emit one terminal sequence and poke, then
    /// run [`end`](Self::end). Defaults to [`end`](Self::end) alone.
    fn terminal(&self, kind: ResourceKind, id: &str) {
        self.end(kind, id);
    }
}

#[cfg(test)]
mod tests {
    use super::ResourceEndSink;
    use crate::ports::subscriber_registry::ResourceKind;

    #[derive(Debug, Default)]
    struct Recorder {
        calls: std::sync::Mutex<Vec<(ResourceKind, String)>>,
    }

    impl ResourceEndSink for Recorder {
        fn end(&self, kind: ResourceKind, id: &str) {
            self.calls
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push((kind, id.to_string()));
        }
    }

    #[test]
    fn terminal_defaults_to_end() {
        let recorder = Recorder::default();
        recorder.terminal(ResourceKind::Session, "s-1");
        let calls = recorder
            .calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0], (ResourceKind::Session, "s-1".to_string()));
    }
}
