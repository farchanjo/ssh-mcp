//! Per-`(peer, uri)` cursor state shared with `resources/read`.

use std::sync::atomic::AtomicU64;
/// Per-`(peer, uri)` cursor state shared with `resources/read`.
#[derive(Debug, Default)]
pub struct PeerProgress {
    /// Byte offset already consumed by the peer (head-pagination cursor).
    pub byte_cursor: AtomicU64,
    /// Highest sequence number the peer has observed. `0` means "no events
    /// seen yet" — sequences allocated by [`crate::adapters::subscription::legacy::SubscriptionRegistry::next_seq`]
    /// always start at `1`.
    pub last_seq_seen: AtomicU64,
}
