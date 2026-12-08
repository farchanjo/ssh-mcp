//! Active transport tier reported back to the caller.

/// Active transport tier reported back to the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RsyncTransportPicked {
    /// Wire-compat client over rsync v31+ (local advertises v32).
    Wire,
    /// Universal SFTP fallback.
    Sftp,
}
