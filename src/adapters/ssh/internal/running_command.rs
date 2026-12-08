//! State for a running async command.

use crate::adapters::config::internal::command_broadcast_cap;
use crate::adapters::ssh::internal::async_command::OutputBuffer;
use crate::adapters::ssh::internal::async_command::OutputChunk;
use crate::adapters::ssh::internal::async_command_info::AsyncCommandInfo;
use crate::adapters::ssh::internal::async_command_status::AsyncCommandStatus;
use arc_swap::ArcSwap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use tokio::sync::OnceCell;
use tokio::sync::broadcast;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
/// State for a running async command.
///
/// All fields are lock-free: snapshots use `ArcSwap`, terminal values use
/// `OnceCell`, and incremental updates flow through a broadcast channel.
/// The reader task owns its local `OutputBuffer` exclusively and re-publishes
/// it after each chunk.
pub struct RunningCommand {
    /// Command metadata.
    pub info: AsyncCommandInfo,
    /// Token to cancel the command.
    pub cancel_token: CancellationToken,
    /// Receiver for status updates.
    pub status_rx: watch::Receiver<AsyncCommandStatus>,
    /// Sender for status updates (kept alive to prevent channel closure).
    #[allow(dead_code, reason = "kept alive to prevent watch channel closure")]
    pub status_tx: watch::Sender<AsyncCommandStatus>,
    /// Snapshot of the current `OutputBuffer`. The reader task publishes
    /// updates via `output_history.store(Arc::new(new_buf))`; readers obtain
    /// a consistent view via `output_history.load_full()`.
    pub output_history: Arc<ArcSwap<OutputBuffer>>,
    /// Live broadcast channel for incremental chunks. New subscribers join
    /// via `output_tx.subscribe()`.
    pub output_tx: broadcast::Sender<OutputChunk>,
    /// Write-once: set to `Some(code)` when the command terminates with an
    /// exit status.
    pub exit_code: Arc<OnceCell<i32>>,
    /// Write-once: set to a description on failure.
    pub error: Arc<OnceCell<String>>,
    /// Whether the command timed out.
    pub timed_out: Arc<AtomicBool>,
}

impl RunningCommand {
    /// Construct a `RunningCommand` with fresh lock-free primitives.
    ///
    /// The broadcast channel capacity is resolved from `SSH_COMMAND_BROADCAST_CAP`
    /// via [`crate::adapters::config::internal::command_broadcast_cap`], with a default of
    /// 1024 frames, a floor of 16, and a hard cap of 65536.
    #[must_use]
    pub fn new(info: AsyncCommandInfo) -> Self {
        let (status_tx, status_rx) = watch::channel(AsyncCommandStatus::Running);
        let cap = command_broadcast_cap();
        let (output_tx, _output_rx) = broadcast::channel(cap);
        Self {
            info,
            cancel_token: CancellationToken::new(),
            status_rx,
            status_tx,
            output_history: Arc::new(ArcSwap::from_pointee(OutputBuffer::with_capacity(
                4096, 1024,
            ))),
            output_tx,
            exit_code: Arc::new(OnceCell::new()),
            error: Arc::new(OnceCell::new()),
            timed_out: Arc::new(AtomicBool::new(false)),
        }
    }
}
