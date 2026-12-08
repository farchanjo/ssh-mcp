//! Status byte tags of an rsync session.

/// Status byte tags. Stable wire bytes are documented per variant so
/// a future loom test can pin the byte layout without referring to
/// the source.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RsyncStatus {
    /// Session minted; not yet emitting frames. Wire byte: `0x01`.
    Pending = 0x01,
    /// Probe phase — server checking remote rsync version /
    /// architecture. Wire byte: `0x02`.
    Probing = 0x02,
    /// Active sync (file-list or delta phase). Wire byte: `0x03`.
    Running = 0x03,
    /// Sync finished cleanly. Wire byte: `0x04`.
    Completed = 0x04,
    /// Sync failed mid-flight. Wire byte: `0x05`.
    Failed = 0x05,
    /// Server-issued cancel landed. Wire byte: `0x06`.
    Cancelled = 0x06,
}

impl RsyncStatus {
    /// Encode as the wire byte. Hand-written match keeps the codec
    /// free of `as` casts (the workspace `as_conversions` lint is
    /// `deny`).
    #[must_use]
    pub const fn byte(self) -> u8 {
        match self {
            Self::Pending => 0x01,
            Self::Probing => 0x02,
            Self::Running => 0x03,
            Self::Completed => 0x04,
            Self::Failed => 0x05,
            Self::Cancelled => 0x06,
        }
    }

    /// Decode from the wire byte. `None` for unknown bytes so the
    /// caller can surface a typed `INTERNAL_ERROR` rather than
    /// panicking.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0x01 => Some(Self::Pending),
            0x02 => Some(Self::Probing),
            0x03 => Some(Self::Running),
            0x04 => Some(Self::Completed),
            0x05 => Some(Self::Failed),
            0x06 => Some(Self::Cancelled),
            _ => None,
        }
    }

    /// `true` once the session reached a terminal state (no further
    /// transitions accepted).
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }
}

#[cfg(test)]
mod tests {
    use super::RsyncStatus;

    #[test]
    fn status_byte_round_trip_through_atomic() {
        for status in [
            RsyncStatus::Pending,
            RsyncStatus::Probing,
            RsyncStatus::Running,
            RsyncStatus::Completed,
            RsyncStatus::Failed,
            RsyncStatus::Cancelled,
        ] {
            let byte = status.byte();
            let back = RsyncStatus::from_byte(byte).unwrap_or_else(|| panic!("byte {byte:#x}"));
            assert_eq!(back, status);
        }
    }

    #[test]
    fn status_byte_decodes_unknown_to_none() {
        assert_eq!(RsyncStatus::from_byte(0x00), None);
        assert_eq!(RsyncStatus::from_byte(0xFF), None);
    }

    #[test]
    fn is_terminal_distinguishes_terminal_from_in_flight_states() {
        assert!(!RsyncStatus::Pending.is_terminal());
        assert!(!RsyncStatus::Probing.is_terminal());
        assert!(!RsyncStatus::Running.is_terminal());
        assert!(RsyncStatus::Completed.is_terminal());
        assert!(RsyncStatus::Failed.is_terminal());
        assert!(RsyncStatus::Cancelled.is_terminal());
    }
}
