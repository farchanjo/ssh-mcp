//! Output-stream port.
//!
//! Surfaces the rolling output buffer maintained by command/shell aggregates
//! to MCP `resources/read` paths. The snapshot value type carries the
//! current cumulative cursor plus the latest sequence number so callers can
//! detect gaps and reconcile head-truncation.

use crate::domain::command_id::CommandId;
use crate::domain::error::DomainError;
use crate::domain::shell_id::ShellId;
use bytes::Bytes;
use std::future::Future;

/// Snapshot of a single output stream at a point in time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputSnapshot {
    /// Cumulative bytes consumed from the head since the producer started.
    pub byte_cursor: u64,
    /// Latest sequence number observed for this stream (`0` when no events
    /// have been allocated yet).
    pub last_seq: u64,
    /// Current rolling buffer contents (cheap to clone — `Bytes` is
    /// reference counted).
    pub stdout: Bytes,
    /// Current rolling stderr buffer contents.
    pub stderr: Bytes,
}

/// Output-stream port. Implementations are async because the production
/// adapter may need to acquire an `arc-swap` snapshot under a debounce
/// guard.
#[trait_variant::make(OutputStreamPort: Send)]
pub trait LocalOutputStreamPort: Sync {
    /// Snapshot the current output for an async command.
    ///
    /// # Errors
    ///
    /// Returns `DomainError::CommandNotFound` if the id is unknown, or
    /// `DomainError::Storage` on backend failure.
    fn snapshot_command(
        &self,
        id: &CommandId,
    ) -> impl Future<Output = Result<OutputSnapshot, DomainError>> + Send;

    /// Snapshot the current output for an interactive shell.
    ///
    /// # Errors
    ///
    /// Returns `DomainError::ShellNotFound` if the id is unknown, or
    /// `DomainError::Storage` on backend failure.
    fn snapshot_shell(
        &self,
        id: &ShellId,
    ) -> impl Future<Output = Result<OutputSnapshot, DomainError>> + Send;

    /// Monotonic count of bytes ever produced on a shell's stdout stream.
    ///
    /// Unlike `snapshot_shell().byte_cursor` (which pins at the rolling
    /// buffer cap once the buffer wraps), this value never decreases — so
    /// long-poll / `wait_for` callers can detect fresh output on a chatty
    /// shell whose buffer is already full. Adapters that do not track
    /// production may return the current snapshot length; the russh adapter
    /// returns the true cumulative counter.
    ///
    /// # Errors
    ///
    /// Returns `DomainError::ShellNotFound` if the id is unknown.
    fn shell_produced_total(
        &self,
        id: &ShellId,
    ) -> impl Future<Output = Result<u64, DomainError>> + Send;

    /// Current shell buffer length in bytes.
    ///
    /// The production adapter answers in `O(1)` from the chunk list; the
    /// default snapshots the whole buffer.
    ///
    /// # Errors
    ///
    /// Returns `DomainError::ShellNotFound` if the id is unknown.
    fn shell_len(&self, id: &ShellId) -> impl Future<Output = Result<u64, DomainError>> + Send {
        async move {
            let snapshot = self.snapshot_shell(id).await?;
            Ok(u64_from_usize(snapshot.stdout.len()))
        }
    }

    /// Current command buffer length in bytes (stdout plus stderr).
    ///
    /// The production adapter answers in `O(1)` from the chunk lists; the
    /// default snapshots the whole buffer.
    ///
    /// # Errors
    ///
    /// Returns `DomainError::CommandNotFound` if the id is unknown.
    fn command_len(&self, id: &CommandId) -> impl Future<Output = Result<u64, DomainError>> + Send {
        async move {
            let snapshot = self.snapshot_command(id).await?;
            Ok(u64_from_usize(snapshot.stdout.len())
                .saturating_add(u64_from_usize(snapshot.stderr.len())))
        }
    }

    /// Snapshot only the shell bytes at `start..`, at most `max`
    /// (`0` returns everything from `start`).
    ///
    /// The returned `stdout` is the window; `byte_cursor` remains the full
    /// buffer length. The production adapter copies `O(window)` bytes.
    ///
    /// # Errors
    ///
    /// Returns `DomainError::ShellNotFound` if the id is unknown.
    fn snapshot_shell_window(
        &self,
        id: &ShellId,
        start: u64,
        max: usize,
    ) -> impl Future<Output = Result<OutputSnapshot, DomainError>> + Send {
        async move {
            let mut snapshot = self.snapshot_shell(id).await?;
            snapshot.byte_cursor = u64_from_usize(snapshot.stdout.len());
            let limit = max_or_max(max);
            snapshot.stdout = take_window(&snapshot.stdout, start, limit);
            snapshot.stderr = Bytes::new();
            Ok(snapshot)
        }
    }

    /// Snapshot only the command bytes at `start..` of the combined
    /// stdout-then-stderr stream, at most `max` (`0` returns everything
    /// from `start`).
    ///
    /// Stdout is served first and stderr takes the remaining budget, so the
    /// delivered total never exceeds `max`. `byte_cursor` remains the full
    /// combined length.
    ///
    /// # Errors
    ///
    /// Returns `DomainError::CommandNotFound` if the id is unknown.
    fn snapshot_command_window(
        &self,
        id: &CommandId,
        start: u64,
        max: usize,
    ) -> impl Future<Output = Result<OutputSnapshot, DomainError>> + Send {
        async move {
            let mut snapshot = self.snapshot_command(id).await?;
            let combined_len = u64_from_usize(snapshot.stdout.len())
                .saturating_add(u64_from_usize(snapshot.stderr.len()));
            snapshot.byte_cursor = combined_len;
            let start = start.min(combined_len);
            let stdout_start = start.min(u64_from_usize(snapshot.stdout.len()));
            let stdout = take_window(&snapshot.stdout, stdout_start, max_or_max(max));
            let remaining = if max == 0 {
                usize::MAX
            } else {
                max.saturating_sub(stdout.len())
            };
            let stderr_start = start.saturating_sub(u64_from_usize(snapshot.stdout.len()));
            let stderr = take_window(&snapshot.stderr, stderr_start, remaining);
            snapshot.stdout = stdout;
            snapshot.stderr = stderr;
            Ok(snapshot)
        }
    }
}

const fn max_or_max(max: usize) -> usize {
    if max == 0 { usize::MAX } else { max }
}

/// Copy `bytes[start..start + limit]`, clamped to the tail.
fn take_window(bytes: &Bytes, start: u64, limit: usize) -> Bytes {
    let len = bytes.len();
    let start = usize::try_from(start).unwrap_or(usize::MAX).min(len);
    let end = start.saturating_add(limit).min(len);
    bytes.slice(start..end)
}

fn u64_from_usize(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::{OutputSnapshot, OutputStreamPort};
    use bytes::Bytes;

    fn _assert_port<T: OutputStreamPort>() {}

    #[test]
    fn snapshot_struct_round_trip() {
        let snap = OutputSnapshot {
            byte_cursor: 42,
            last_seq: 7,
            stdout: Bytes::from_static(b"hello"),
            stderr: Bytes::new(),
        };
        assert_eq!(snap.byte_cursor, 42);
        assert_eq!(snap.last_seq, 7);
        assert_eq!(snap.stdout.as_ref(), b"hello");
        assert!(snap.stderr.is_empty());
    }
}
