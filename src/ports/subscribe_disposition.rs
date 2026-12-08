//! What a subscribe call did to the `(peer, uri)` entry.

/// What a [`crate::ports::local_subscriber_registry_async::LocalSubscriberRegistryAsync::subscribe`]
/// call did to the `(peer, uri)` entry: it created one or refreshed an
/// existing one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubscribeDisposition {
    /// The pair had no entry; one was created.
    Created,
    /// The pair already had an entry; it was replaced in place.
    Refreshed,
}
