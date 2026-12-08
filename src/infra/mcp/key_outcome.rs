//! Outcome of inspecting the `_meta` envelope for an idempotency key.

/// Outcome of inspecting the `_meta` envelope for an idempotency key.
#[derive(Debug, Clone)]
pub enum KeyOutcome {
    /// The caller did not supply a key; idempotency is OFF for this call.
    Absent,
    /// The caller supplied a valid key (1..=`IDEMPOTENCY_KEY_MAX_BYTES`).
    Present(String),
    /// The caller supplied an oversized key; emit
    /// `IDEMPOTENCY_KEY_TOO_LONG` and skip the use case.
    TooLong,
}
