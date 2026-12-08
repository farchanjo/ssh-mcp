//! Outcome of the ADR 0010 length-prefix resume preflight.

/// Outcome of the ADR 0010 length-prefix resume preflight.
///
/// Computed once per transfer, before the streaming task spawns; carried
/// through [`crate::adapters::sftp::internal::sftp::TransferShared`] into the chunk loop so the loop can decide
/// whether to truncate, skip, or seek the destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResumePlan {
    /// Fresh transfer — open destination with `TRUNCATE` semantics and
    /// stream from byte 0. Identical to v6.0 behaviour. This is also
    /// what `resume = false` always returns.
    Truncate,
    /// Destination already matches the source length — short-circuit
    /// the chunk loop and emit `Completed` synchronously. The transfer
    /// reports `bytes_transferred = total_bytes` (everything was already
    /// in place) and `resumed_from = total_bytes`.
    Skip { total_bytes: u64 },
    /// Destination is shorter than the source — open without `TRUNCATE`,
    /// seek both endpoints to `offset`, and ramp progress from `offset`
    /// to `total_bytes`.
    Resume { offset: u64, total_bytes: u64 },
}

impl ResumePlan {
    /// Byte offset the destination is positioned at when the chunk loop
    /// starts. `0` for [`ResumePlan::Truncate`], `offset` for
    /// [`ResumePlan::Resume`], `total_bytes` for [`ResumePlan::Skip`].
    #[must_use]
    pub const fn start_offset(&self) -> u64 {
        match self {
            Self::Truncate => 0,
            Self::Skip { total_bytes } => *total_bytes,
            Self::Resume { offset, .. } => *offset,
        }
    }

    /// Convenience predicate — `true` only for [`ResumePlan::Skip`].
    #[must_use]
    pub const fn is_skip(&self) -> bool {
        matches!(self, Self::Skip { .. })
    }
}
