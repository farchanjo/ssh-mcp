//! Errors surfaced by the dispatcher.

/// Errors surfaced by the dispatcher.
///
/// The variants are intentionally narrow: only fatal problems
/// (closed mpsc) bubble up. Per-op failures (auth errors, invalid
/// args) become `Event::Err` rather than `DispatchError`.
#[derive(Debug, thiserror::Error)]
pub enum DispatchError {
    /// The outbound mpsc receiver has been dropped (typically because
    /// the formatter exited). The daemon main loop should treat this
    /// as a fatal stop signal.
    #[error("event mpsc receiver closed")]
    TxClosed,
}
