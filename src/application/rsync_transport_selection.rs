//! Transport selection requested by the inbound `ssh_rsync` call.

/// Transport selection requested by the inbound `ssh_rsync` call.
///
/// Mirrors [`crate::infra::mcp::args::rsync::RsyncTransportArg`] but
/// stays in the application layer so the use case does not depend on
/// the inbound DTO crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RsyncTransportSelection {
    /// Probe the remote and prefer wire-compat; fall back to SFTP.
    #[default]
    Auto,
    /// Force the wire-compat client (rsync v31+; local negotiates v32,
    /// downgrades to v31 against legacy servers). Returns
    /// `RsyncVersionTooOld` when the remote rsync is missing or older
    /// than v3.2.0 (protocol < 31).
    Wire,
    /// Skip the probe; drive the SFTP fallback path.
    Sftp,
}
