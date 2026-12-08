//! Interactive shell session management.
//!
//! This module provides types for persistent interactive PTY shell sessions.
//! Shells maintain a continuous output buffer that can be read incrementally
//! and accept input via channel writes.
//!
//! # Architecture (v3.0 — lock-free)
//!
//! - `RunningShell`: lock-free state. The reader task owns its local growth
//!   buffer exclusively and republishes it through `history` (`ArcSwap`)
//!   plus incremental chunks via `output_tx` (`broadcast`). Writers send
//!   to a dedicated writer task through an `mpsc::Sender<WriteRequest>`,
//!   so the russh `ChannelWriteHalf` is owned by exactly one task with
//!   no `Mutex` involved.
//! - `RingBuffer`: cheap-to-clone snapshot wrapping a `Bytes` payload.
//! - `WriteRequest`: outbound input frame or close signal.
//! - Storage is handled by `storage::ShellStorage` trait implementations.
//!
//! # Use Cases
//!
//! - Interactive sessions (SOL/IPMI/OOB console access)
//! - Commands requiring PTY allocation (sudo, top, htop)
//! - Persistent shell sessions for multi-step workflows

use crate::adapters::config::internal::shell_broadcast_cap;
use crate::adapters::ssh::internal::chunked::ChunkedBytes;
use arc_swap::ArcSwap;
use bytes::Bytes;
use russh::ChannelWriteHalf;
use russh::client;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::{Notify, broadcast};
use tokio_util::sync::CancellationToken;

/// Write handle for sending input to a shell channel.
///
/// Wraps `russh::ChannelWriteHalf` to provide a `Send` interface for the
/// dedicated writer task. The task owns this exclusively — there is no
/// `Mutex` around it.
pub struct ChannelWriter {
    pub(crate) write_half: ChannelWriteHalf<client::Msg>,
}

impl ChannelWriter {
    /// Create a new channel writer from a channel write half.
    pub const fn new(write_half: ChannelWriteHalf<client::Msg>) -> Self {
        Self { write_half }
    }

    /// Send data (text, keystrokes, escape sequences) to the shell.
    pub async fn write(&self, data: &[u8]) -> Result<(), String> {
        self.write_half
            .data(data)
            .await
            .map_err(|e| format!("Failed to write to shell: {e}"))
    }

    /// Close the channel gracefully.
    pub async fn close(&self) -> Result<(), String> {
        self.write_half
            .close()
            .await
            .map_err(|e| format!("Failed to close shell channel: {e}"))
    }
}

/// Lightweight rolling buffer holding the most recent N bytes (head-truncated).
///
/// Cloning is cheap: the frozen chunks are behind one `Arc` and the active
/// tail is reference-counted. Readers obtain a consistent view via
/// `RunningShell::history.load_full()` without locking.
#[derive(Debug, Clone, Default)]
pub struct RingBuffer {
    /// Current contents of the rolling buffer.
    pub data: ChunkedBytes,
}

impl RingBuffer {
    /// Current buffer length in bytes.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.data.len()
    }

    /// Whether the buffer holds no bytes.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Flatten the buffer into a single `Bytes`.
    #[must_use]
    pub fn to_bytes(&self) -> Bytes {
        self.data.to_bytes()
    }

    /// Copy the bytes at `start..`, at most `max` (`0` returns the tail).
    #[must_use]
    pub fn slice_from(&self, start: u64, max: usize) -> Bytes {
        self.data.slice_from(start, max)
    }
}

/// Outbound write frame consumed by the dedicated writer task.
///
/// `Data` carries arbitrary input bytes; `Close` requests a graceful
/// channel close and ends the writer loop.
#[derive(Debug)]
pub enum WriteRequest {
    /// Bytes to forward through `ChannelWriter::write`.
    Data(Bytes),
    /// Graceful close request — the writer task closes the channel and exits.
    Close,
}

/// State for a running interactive shell session.
///
/// All fields are lock-free: snapshots use `ArcSwap`, activity tracking is
/// an `AtomicU64` (epoch ms), and live fan-out uses a broadcast channel +
/// `Notify`. Input routing and per-shell metadata are owned by the parent
/// adapter (see [`crate::adapters::ssh::russh_adapter::ShellRecord`]) so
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

/// Maximum number of concurrent shells per session.
pub const MAX_SHELLS_PER_SESSION: usize = 10;

/// Current wall-clock time as milliseconds since the Unix epoch.
///
/// Falls back to `0` when the system clock is set before 1970, which
/// is fine for the inactivity TTL comparisons that consume this value.
#[must_use]
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "test assertions may use unwrap on infallible mpsc / broadcast / watch operations"
)]
mod tests {

    mod constants {
        use crate::adapters::ssh::internal::shell::MAX_SHELLS_PER_SESSION;

        #[test]
        fn test_shell_limit() {
            assert_eq!(MAX_SHELLS_PER_SESSION, 10);
        }

        #[test]
        fn test_max_shells_is_reasonable() {
            assert!(MAX_SHELLS_PER_SESSION >= 1);
            assert!(MAX_SHELLS_PER_SESSION <= 50);
        }
    }

    mod running_shell {
        use crate::adapters::ssh::internal::shell::RunningShell;
        use crate::adapters::ssh::internal::shell::WriteRequest;
        use crate::domain::ringbuffer::RingBuffer;
        use arc_swap::ArcSwap;
        use bytes::Bytes;
        use std::sync::Arc;
        use std::sync::atomic::Ordering;
        use tokio::sync::Notify;
        use tokio::sync::mpsc;
        use tokio_util::sync::CancellationToken;

        #[tokio::test]
        async fn test_cancellation_token() {
            let token = CancellationToken::new();
            assert!(!token.is_cancelled());

            token.cancel();
            assert!(token.is_cancelled());
        }

        #[tokio::test]
        async fn test_history_arc_swap_is_lock_free() {
            let history = Arc::new(ArcSwap::from_pointee(RingBuffer::default()));

            let writer_history = Arc::clone(&history);
            let writer = tokio::spawn(async move {
                let mut first = RingBuffer::default();
                first.data.push(Bytes::from_static(b"first"), 0);
                writer_history.store(Arc::new(first));
                let mut second = RingBuffer::default();
                second.data.push(Bytes::from_static(b"second chunk"), 0);
                writer_history.store(Arc::new(second));
            });
            writer.await.unwrap();

            let snap = history.load_full();
            assert_eq!(snap.data.to_bytes().as_ref(), b"second chunk");
        }

        #[tokio::test]
        async fn test_running_shell_new_has_lock_free_state() {
            let shell = RunningShell::new(CancellationToken::new(), 10 * 1024 * 1024);

            // History snapshot is reachable without locks.
            let snap = shell.history.load_full();
            assert!(snap.data.is_empty());

            // Broadcast channel accepts subscribers.
            let mut sub = shell.output_tx.subscribe();
            shell.output_tx.send(Bytes::from_static(b"hello")).unwrap();
            match sub.recv().await {
                Ok(bytes) => assert_eq!(bytes.as_ref(), b"hello"),
                Err(e) => panic!("expected hello, got {e}"),
            }

            // last_activity_ms is populated and monotonic-ish.
            let ts = shell.last_activity_ms.load(Ordering::Relaxed);
            assert!(ts > 0);
        }

        #[tokio::test]
        async fn test_write_request_data_carries_bytes() {
            let req = WriteRequest::Data(Bytes::from_static(b"abc"));
            match req {
                WriteRequest::Data(bytes) => assert_eq!(bytes.as_ref(), b"abc"),
                WriteRequest::Close => panic!("wrong variant"),
            }
        }

        #[tokio::test]
        async fn test_write_request_close_variant() {
            let req = WriteRequest::Close;
            match req {
                WriteRequest::Close => {}
                WriteRequest::Data(_) => panic!("wrong variant"),
            }
        }

        #[tokio::test]
        async fn test_input_mpsc_routes_to_writer_task() {
            let (input_tx, mut input_rx) = mpsc::channel::<WriteRequest>(4);

            input_tx
                .send(WriteRequest::Data(Bytes::from_static(b"ls\n")))
                .await
                .unwrap();
            input_tx.send(WriteRequest::Close).await.unwrap();
            drop(input_tx);

            match input_rx.recv().await {
                Some(WriteRequest::Data(bytes)) => assert_eq!(bytes.as_ref(), b"ls\n"),
                other => panic!("unexpected first frame: {other:?}"),
            }
            match input_rx.recv().await {
                Some(WriteRequest::Close) => {}
                other => panic!("unexpected second frame: {other:?}"),
            }
            assert!(input_rx.recv().await.is_none());
        }

        #[tokio::test]
        async fn test_data_notify_wakes_waiters() {
            let notify = Arc::new(Notify::new());

            let waiter_notify = Arc::clone(&notify);
            let waiter = tokio::spawn(async move {
                waiter_notify.notified().await;
            });

            // Give the waiter a moment to register.
            tokio::task::yield_now().await;
            notify.notify_waiters();
            waiter.await.unwrap();
        }
    }

    mod helpers {
        use crate::adapters::ssh::internal::shell::now_ms;

        #[test]
        fn test_now_ms_is_monotonically_increasing_or_equal() {
            let a = now_ms();
            let b = now_ms();
            assert!(b >= a);
        }
    }

    mod ring_buffer {
        use crate::domain::ringbuffer::RingBuffer;
        use arc_swap::ArcSwap;
        use bytes::Bytes;
        use std::sync::Arc;

        #[test]
        fn default_is_empty() {
            let buf = RingBuffer::default();
            assert!(buf.data.is_empty());
        }

        #[test]
        fn test_clone_shares_underlying_bytes() {
            let mut buf = RingBuffer::default();
            buf.data.push(Bytes::from_static(b"hello"), 0);
            let cloned = buf.clone();
            assert_eq!(buf.data.to_bytes(), cloned.data.to_bytes());
            assert!(buf.data.shares_blocks(&cloned.data));
        }

        #[test]
        fn snapshot_shares_chunks_sync() {
            snapshot_shares_chunks();
        }

        #[tokio::test]
        async fn snapshot_shares_chunks() {
            let history = Arc::new(ArcSwap::from_pointee(RingBuffer::default()));
            let mut first = RingBuffer::default();
            first.data.push(Bytes::from(vec![b'x'; 64 * 1024]), 0);
            history.store(Arc::new(first));

            let snapshot = history.load_full();
            let mut next = RingBuffer::clone(&snapshot);
            next.data.push(Bytes::from_static(b"tail"), 0);
            history.store(Arc::new(next));

            let latest = history.load_full();
            assert!(latest.data.shares_blocks(&snapshot.data));
            assert_eq!(latest.data.len(), 64 * 1024 + 4);
            assert!(latest.data.to_bytes().ends_with(b"tail"));
        }
    }
}
