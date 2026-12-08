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
use russh::ChannelWriteHalf;
use russh::client;
use std::time::{SystemTime, UNIX_EPOCH};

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
        use crate::adapters::ssh::internal::running_shell::RunningShell;
        use crate::adapters::ssh::internal::write_request::WriteRequest;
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
        use crate::adapters::ssh::internal::ring_buffer::RingBuffer;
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
