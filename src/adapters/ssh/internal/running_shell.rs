//! State for a running interactive shell session.

use crate::adapters::config::internal::shell_broadcast_cap;
use crate::adapters::ssh::internal::ring_buffer::RingBuffer;
use crate::adapters::ssh::internal::shell::now_ms;
use arc_swap::ArcSwap;
use bytes::Bytes;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use tokio::sync::Notify;
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;
/// State for a running interactive shell session.
///
/// All fields are lock-free: snapshots use `ArcSwap`, activity tracking is
/// an `AtomicU64` (epoch ms), and live fan-out uses a broadcast channel +
/// `Notify`. Input routing and per-shell metadata are owned by the parent
/// adapter (see [`crate::adapters::ssh::shell_record::ShellRecord`]) so
/// this struct stays minimal and lock-free.
pub struct RunningShell {
    /// Token to cancel the background reader and writer tasks.
    pub cancel_token: CancellationToken,
    /// Lock-free snapshot of the rolling output buffer.
    /// Reader task swaps a fresh `Arc` after each chunk; consumers
    /// (`ssh_shell_read`, future MCP resources) `load_full()` to obtain
    /// a consistent snapshot without locking.
    pub history: Arc<ArcSwap<RingBuffer>>,
    /// Live broadcast of incremental chunks to MCP subscribers and any
    /// long-poll / `wait_for` paths. Capacity from
    /// `SSH_SHELL_BROADCAST_CAP`.
    pub output_tx: broadcast::Sender<Bytes>,
    /// Wake source for intra-server long-poll readers (`ssh_shell_read.wait`,
    /// `ssh_shell_wait_for`). Notified after every successful append.
    pub data_notify: Arc<Notify>,
    /// Last read/write activity in epoch millis. Tracked atomically so
    /// the inactivity monitor can read it without taking a lock.
    pub last_activity_ms: Arc<AtomicU64>,
    /// Maximum output buffer size in bytes (oldest data is truncated when
    /// exceeded). Wrapped in an `Arc<AtomicU64>` so it can be tuned at
    /// runtime without touching the reader task.
    pub max_buffer_size: Arc<AtomicU64>,
    /// Monotonic count of every byte ever appended to the rolling output
    /// buffer, incremented before head-truncation. Unlike the snapshot
    /// length (which pins at `max_buffer_size` once the buffer wraps),
    /// this never decreases, so long-poll / `wait_for` readers can detect
    /// fresh output on a chatty shell whose buffer has already reached the
    /// cap. Surfaced via `OutputStreamPort::shell_produced_total`.
    pub produced_total: Arc<AtomicU64>,
}

impl RunningShell {
    /// Build a `RunningShell` with fresh lock-free primitives.
    ///
    /// The broadcast channel capacity is resolved via
    /// [`crate::adapters::config::internal::shell_broadcast_cap`]
    /// (default 1024, floor 16, hard cap 65536).
    #[must_use]
    pub fn new(cancel_token: CancellationToken, max_buffer_size: u64) -> Self {
        let cap = shell_broadcast_cap();
        let (output_tx, _output_rx) = broadcast::channel(cap);
        Self {
            cancel_token,
            history: Arc::new(ArcSwap::from_pointee(RingBuffer::default())),
            output_tx,
            data_notify: Arc::new(Notify::new()),
            last_activity_ms: Arc::new(AtomicU64::new(now_ms())),
            max_buffer_size: Arc::new(AtomicU64::new(max_buffer_size)),
            produced_total: Arc::new(AtomicU64::new(0)),
        }
    }
}
