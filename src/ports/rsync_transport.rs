//! Rsync transport port (ADR 0011).
//!
//! Abstracts the actual sync driver (wire-compat client over rsync v31
//! or SFTP fallback) so the use-case layer can remain ignorant of
//! whether the bytes flow through `rsync --server` or through a plain
//! SFTP `readdir` + `stat` + `read` + `write` + `setstat` chain.
//!
//! Both impls are async and need `Send`-bounded futures (the use cases
//! drive them inside `tokio::spawn`); the port follows the v4
//! `trait_variant::make` pattern so the AFIT version stays the source
//! of truth and the `Send`-bounded alias (`RsyncTransportPort`) is the
//! public surface used by the use cases.
//!
//! v7.0.0-alpha.2 retrenchment note: the `send_op` method that
//! previously surfaced the deleted `RsyncOpPayload` enum was removed —
//! the agent-binary path that consumed it is gone, and the new Wire +
//! SFTP transports drive their on-the-wire operations through
//! transport-specific codecs that do not benefit from a generic op
//! enum.

use crate::adapters::rsync::types::RsyncProgressEvent;
use crate::domain::error::DomainError;
use crate::domain::rsync_ids::RsyncId;
use crate::ports::rsync_start_outcome::RsyncStartOutcome;
use crate::ports::rsync_start_request::RsyncStartRequest;

/// Rsync transport port. Implementations are async (network I/O).
#[trait_variant::make(RsyncTransportPort: Send)]
pub trait LocalRsyncTransportPort: Sync {
    /// Open a new sync session and return the minted [`RsyncId`] plus
    /// the transport tier the planner picked.
    ///
    /// # Errors
    ///
    /// Returns `DomainError::RsyncNotFound`,
    /// `DomainError::RsyncVersionTooOld`,
    /// `DomainError::RsyncProtocolError`, or
    /// `DomainError::SftpFeatureMissing` depending on the failure
    /// point.
    async fn start_session(
        &self,
        request: RsyncStartRequest,
    ) -> Result<RsyncStartOutcome, DomainError>;

    /// Pull the next progress event off the session. Returns `Ok(None)`
    /// when the session reached a terminal state and no more events
    /// will arrive.
    ///
    /// # Errors
    ///
    /// Returns `DomainError::RsyncProtocolError` /
    /// `DomainError::RsyncPartialTransfer` for transport-level faults.
    async fn recv_event(
        &self,
        rsync_id: &RsyncId,
    ) -> Result<Option<RsyncProgressEvent>, DomainError>;

    /// Close the session and release all resources. Idempotent: a
    /// double close on the same id is a no-op.
    ///
    /// # Errors
    ///
    /// Returns `DomainError::RsyncProtocolError` if the close handshake
    /// fails; unknown ids are collapsed into `Ok(())` to keep the
    /// close path idempotent.
    async fn close(&self, rsync_id: &RsyncId) -> Result<(), DomainError>;
}

#[cfg(test)]
mod tests {
    use super::RsyncTransportPort;

    fn _assert_port<T: RsyncTransportPort>() {}
}
