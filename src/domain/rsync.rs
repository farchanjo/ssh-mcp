//! Domain aggregate for an active rsync sync session.
//!
//! Mirrors the lock-free style of the existing
//! [`crate::domain::transfer::TransferEntity`] and the adapter-level
//! [`crate::adapters::lifecycle::refcount::ResourceLifecycle`]:
//!
//! - Status encoded as an [`AtomicU8`] so concurrent
//!   `complete` / `fail` / `cancel` paths converge through
//!   `compare_exchange`.
//! - Counters encoded as [`std::sync::atomic::AtomicU64`] so progress reads from a
//!   subscriber lane never block the producer that just emitted a
//!   delta token.
//! - Stats snapshot is rebuilt from the atomic counters on each read
//!   (see [`RsyncSession::counters`]). The [`crate::domain::rsync_stats::RsyncStats`] type is
//!   `Copy`, so a per-read assembly costs the same as an
//!   `ArcSwap<RsyncStats>` load on the hot path while keeping the
//!   domain layer free of the `arc-swap` dependency (the domain
//!   layer rules in [`crate::domain`] cap the import surface to
//!   `std`, `serde`, `serde_json`, `chrono`, `thiserror`,
//!   `schemars`, `bytes`).
//! - Zero `Mutex`. The producer / consumer threads land in the
//!   future Wire / SFTP transports; the push lane wires through the
//!   v5 channel-mux pipeline unchanged.

use crate::domain::ids::SessionId;
use crate::domain::rsync_counters::RsyncCounters;
use crate::domain::rsync_ids::RsyncId;
use crate::domain::rsync_status::RsyncStatus;
use crate::domain::terminal_status::TerminalStatus;
use std::sync::atomic::{AtomicU8, Ordering};

/// Active rsync sync session aggregate.
///
/// Constructed by the use case layer (`RsyncSyncUseCase` — phase 5+);
/// the host stores it under an [`crate::domain::ids::SessionId`]-keyed
/// repository. Every read counter is `Acquire`, every write is
/// `Release`, mirroring the lifecycle adapter's memory ordering.
#[derive(Debug)]
pub struct RsyncSession {
    /// Stable identifier.
    id: RsyncId,
    /// Session that owns the russh channel.
    session_id: SessionId,
    /// Status byte. CAS'd through [`RsyncSession::transition`].
    status: AtomicU8,
    /// Progress counters, incremented per file outcome.
    counters: RsyncCounters,
}

impl RsyncSession {
    /// Mint a fresh session in [`RsyncStatus::Pending`]. All counters
    /// start at zero. Use [`RsyncCounters::plan_totals`] to seed the
    /// planner totals once the file-list phase finishes.
    #[must_use]
    pub const fn new(id: RsyncId, session_id: SessionId) -> Self {
        Self {
            id,
            session_id,
            status: AtomicU8::new(RsyncStatus::Pending.byte()),
            counters: RsyncCounters::new(),
        }
    }

    /// Stable identifier.
    #[must_use]
    pub const fn id(&self) -> &RsyncId {
        &self.id
    }

    /// Session that owns the russh channel.
    #[must_use]
    pub const fn session_id(&self) -> &SessionId {
        &self.session_id
    }

    /// Borrow the progress counters.
    #[must_use]
    pub const fn counters(&self) -> &RsyncCounters {
        &self.counters
    }

    /// Read the current status byte and decode it. Fallback to
    /// [`RsyncStatus::Pending`] in the impossible case the byte got
    /// corrupted (defensive — keeps callers from panicking).
    #[must_use]
    pub fn status(&self) -> RsyncStatus {
        let byte = self.status.load(Ordering::Acquire);
        RsyncStatus::from_byte(byte).unwrap_or(RsyncStatus::Pending)
    }

    /// CAS-driven status transition. Returns `Ok(())` on a successful
    /// transition, `Err(actual_status)` on contention (caller can
    /// branch on the observed state). Terminal-status transitions
    /// land at most once — the second writer observes the prior
    /// terminal state in `Err`.
    ///
    /// # Errors
    ///
    /// Returns the observed (non-`from`) status when the CAS fails.
    pub fn transition(&self, from: RsyncStatus, to: RsyncStatus) -> Result<(), RsyncStatus> {
        match self.status.compare_exchange(
            from.byte(),
            to.byte(),
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => Ok(()),
            Err(actual_byte) => {
                Err(RsyncStatus::from_byte(actual_byte).unwrap_or(RsyncStatus::Pending))
            }
        }
    }

    /// Force-flip the status to the terminal `outcome` regardless of
    /// the current state. Idempotent: a subsequent terminal transition
    /// observes the terminal state and returns without changing it.
    pub fn terminate(&self, outcome: TerminalStatus) {
        let target = RsyncStatus::from(outcome);
        let mut current = self.status.load(Ordering::Acquire);
        loop {
            if let Some(status) = RsyncStatus::from_byte(current)
                && status.is_terminal()
            {
                return;
            }
            match self.status.compare_exchange_weak(
                current,
                target.byte(),
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return,
                Err(actual) => current = actual,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RsyncSession;
    use crate::domain::file_outcome::FileOutcome;
    use crate::domain::ids::SessionId;
    use crate::domain::rsync_ids::RsyncId;
    use crate::domain::rsync_status::RsyncStatus;
    use crate::domain::terminal_status::TerminalStatus;

    fn fresh() -> RsyncSession {
        RsyncSession::new(
            RsyncId::new("rs-1".to_string()),
            SessionId::new("sess-1".to_string()),
        )
    }

    #[test]
    fn fresh_session_starts_pending_with_zero_counters() {
        let s = fresh();
        assert_eq!(s.status(), RsyncStatus::Pending);
        let stats = s.counters().snapshot();
        assert_eq!(stats.files_total, 0);
        assert_eq!(stats.files_done, 0);
        assert_eq!(stats.bytes_total, 0);
        assert_eq!(stats.bytes_transferred, 0);
        assert_eq!(stats.bytes_skipped, 0);
        assert_eq!(stats.files_deleted, 0);
        assert_eq!(stats.files_failed, 0);
    }

    #[test]
    fn ids_round_trip_through_accessors() {
        let s = fresh();
        assert_eq!(s.id().as_str(), "rs-1");
        assert_eq!(s.session_id().as_str(), "sess-1");
    }

    #[test]
    fn with_files_and_bytes_total_publishes_to_snapshot() {
        let s = fresh();
        s.counters().plan_totals(100, 4_096_000);
        let stats = s.counters().snapshot();
        assert_eq!(stats.files_total, 100);
        assert_eq!(stats.bytes_total, 4_096_000);
    }

    #[test]
    fn record_file_done_accumulates_bytes_and_files() {
        let s = fresh();
        s.counters().record(FileOutcome::Done {
            bytes_transferred: 1024,
            bytes_skipped: 0,
        });
        s.counters().record(FileOutcome::Done {
            bytes_transferred: 0,
            bytes_skipped: 4096,
        });
        s.counters().record(FileOutcome::Done {
            bytes_transferred: 2048,
            bytes_skipped: 1024,
        });
        let stats = s.counters().snapshot();
        assert_eq!(stats.files_done, 3);
        assert_eq!(stats.bytes_transferred, 1024 + 0 + 2048);
        assert_eq!(stats.bytes_skipped, 0 + 4096 + 1024);
    }

    #[test]
    fn record_file_deleted_increments_counter() {
        let s = fresh();
        s.counters().record(FileOutcome::Deleted);
        s.counters().record(FileOutcome::Deleted);
        assert_eq!(s.counters().snapshot().files_deleted, 2);
    }

    #[test]
    fn record_file_failed_increments_counter() {
        let s = fresh();
        s.counters().record(FileOutcome::Failed);
        assert_eq!(s.counters().snapshot().files_failed, 1);
    }

    #[test]
    fn transition_runs_when_from_state_matches() {
        let s = fresh();
        s.transition(RsyncStatus::Pending, RsyncStatus::Probing)
            .unwrap_or_else(|err| panic!("transition: {err:?}"));
        assert_eq!(s.status(), RsyncStatus::Probing);
        s.transition(RsyncStatus::Probing, RsyncStatus::Running)
            .unwrap_or_else(|err| panic!("transition: {err:?}"));
        assert_eq!(s.status(), RsyncStatus::Running);
    }

    #[test]
    fn transition_returns_observed_state_on_mismatch() {
        let s = fresh();
        // Trying to go Pending -> Running short-circuits the Probing
        // transition.
        let observed = s
            .transition(RsyncStatus::Probing, RsyncStatus::Running)
            .unwrap_err();
        assert_eq!(observed, RsyncStatus::Pending);
        // The status byte was unchanged.
        assert_eq!(s.status(), RsyncStatus::Pending);
    }

    #[test]
    fn complete_lands_terminal_state_idempotently() {
        let s = fresh();
        s.terminate(TerminalStatus::Completed);
        assert_eq!(s.status(), RsyncStatus::Completed);
        // Subsequent terminal calls observe the terminal state and
        // do not flip back.
        s.terminate(TerminalStatus::Failed);
        assert_eq!(s.status(), RsyncStatus::Completed);
        s.terminate(TerminalStatus::Cancelled);
        assert_eq!(s.status(), RsyncStatus::Completed);
    }

    #[test]
    fn fail_lands_terminal_state_idempotently() {
        let s = fresh();
        s.terminate(TerminalStatus::Failed);
        assert_eq!(s.status(), RsyncStatus::Failed);
        s.terminate(TerminalStatus::Completed);
        s.terminate(TerminalStatus::Cancelled);
        assert_eq!(s.status(), RsyncStatus::Failed);
    }

    #[test]
    fn cancel_lands_terminal_state_idempotently() {
        let s = fresh();
        s.terminate(TerminalStatus::Cancelled);
        assert_eq!(s.status(), RsyncStatus::Cancelled);
        s.terminate(TerminalStatus::Completed);
        s.terminate(TerminalStatus::Failed);
        assert_eq!(s.status(), RsyncStatus::Cancelled);
    }

    #[test]
    fn snapshot_observes_writes_published_via_record_helpers() {
        let s = fresh();
        s.counters().plan_totals(10, 1024);
        s.counters().record(FileOutcome::Done {
            bytes_transferred: 256,
            bytes_skipped: 0,
        });
        s.counters().record(FileOutcome::Done {
            bytes_transferred: 0,
            bytes_skipped: 256,
        });
        s.counters().record(FileOutcome::Deleted);
        s.counters().record(FileOutcome::Failed);
        let stats = s.counters().snapshot();
        assert_eq!(stats.files_total, 10);
        assert_eq!(stats.files_done, 2);
        assert_eq!(stats.bytes_total, 1024);
        assert_eq!(stats.bytes_transferred, 256);
        assert_eq!(stats.bytes_skipped, 256);
        assert_eq!(stats.files_deleted, 1);
        assert_eq!(stats.files_failed, 1);
    }
}
