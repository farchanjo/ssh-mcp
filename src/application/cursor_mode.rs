//! `?cursor=` mode requested by the inbound caller.

/// `?cursor=` mode requested by the inbound caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorMode {
    /// Per-peer cursor stored in the subscription registry.
    Auto,
    /// Absolute byte offset.
    At(u64),
    /// Full snapshot (no cursor / `?cursor=0`).
    Snapshot,
}
