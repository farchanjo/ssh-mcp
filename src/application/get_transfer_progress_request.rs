//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::transfer_id::TransferId;
use std::time::Duration;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone)]
pub struct GetTransferProgressRequest {
    /// Transfer to snapshot.
    pub transfer_id: TransferId,
    /// `true` to block until the transfer reaches a terminal state or the
    /// wait deadline expires.
    pub wait: bool,
    /// Optional wait deadline. `None` falls back to
    /// [`crate::application::get_transfer_progress::DEFAULT_WAIT_TIMEOUT`]; values above [`crate::application::get_transfer_progress::MAX_WAIT_TIMEOUT`] are
    /// clamped down transparently.
    pub wait_timeout: Option<Duration>,
}
