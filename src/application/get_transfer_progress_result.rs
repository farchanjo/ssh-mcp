//! Outbound DTO surfacing every observable result the rmcp tool wrapper

use crate::domain::transfer_direction::TransferDirection;
use crate::domain::transfer_id::TransferId;
use crate::domain::transfer_status::TransferStatus;

/// Outbound DTO surfacing every observable result the rmcp tool wrapper
/// must render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetTransferProgressResult {
    /// Echoed back so the caller can correlate without recreating the
    /// request.
    pub transfer_id: TransferId,
    /// Direction of the transfer (`upload` / `download`).
    pub direction: TransferDirection,
    /// Lifecycle state observed at snapshot time.
    pub status: TransferStatus,
    /// Bytes transferred so far.
    pub bytes_transferred: u64,
    /// Total bytes the transfer will move (snapshot at start time).
    pub total_bytes: u64,
    /// Optional terminal failure description (set when `status` is `Failed`).
    pub error: Option<String>,
    /// Latest sequence number the use case observed. The current
    /// [`crate::ports::transfer_repo::TransferRepository`] surface does not expose a per-transfer event
    /// counter so this field is always `0` in the v4 hexagonal layout —
    /// the field is preserved for forward compatibility with the v3 wire
    /// shape and will start carrying a real value once the
    /// `transfer://<id>/progress` event stream is plumbed through the
    /// subscription registry's `current_seq` accessor.
    pub last_seq: u64,
}
