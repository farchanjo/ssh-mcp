//! Outcome of attempting to run the capability probe.

use crate::adapters::rsync::sftp::probe::SftpFeatures;
/// Outcome of attempting to run the capability probe.
///
/// The probe's own scratch-directory `mkdir` can fail for reasons that
/// have nothing to do with the server's SFTP capabilities — a
/// permission-denied home directory, a `chroot`ed `internal-sftp` jail,
/// or (before the scratch path was made unique per call) a race between
/// two concurrent probes on the same session. That is an
/// **infrastructure failure to run the probe**, not a genuine "this
/// server refuses `setstat`/`symlink`" result, and it must never be
/// cached as one: caching it would permanently wedge every later
/// `ssh_rsync` call on the session behind a stale `nothing_supported`
/// verdict. [`ProbeOutcome`] lets the caller tell the two apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeOutcome {
    /// The scratch directory was created and both capability checks ran
    /// to completion; the wrapped [`SftpFeatures`] is a genuine result
    /// safe to cache for the rest of the session.
    Ran(SftpFeatures),
    /// The probe's scratch-directory `mkdir` failed before any
    /// capability check could run. Callers must fall back to the
    /// pessimistic [`SftpFeatures::nothing_supported`] for *this* call
    /// only, and must NOT cache it — the next call gets a fresh
    /// (unique-path) retry.
    InfraFailure,
}

impl ProbeOutcome {
    /// Features to use for the call that produced this outcome,
    /// regardless of whether the probe genuinely ran. Check
    /// [`Self::should_cache`] before persisting this into a
    /// session-keyed cache.
    #[must_use]
    pub const fn features(self) -> SftpFeatures {
        match self {
            Self::Ran(features) => features,
            Self::InfraFailure => SftpFeatures::nothing_supported(),
        }
    }

    /// `true` when this outcome reflects a genuine capability probe
    /// that ran to completion, i.e. it is safe to cache.
    #[must_use]
    pub const fn should_cache(self) -> bool {
        matches!(self, Self::Ran(_))
    }
}
