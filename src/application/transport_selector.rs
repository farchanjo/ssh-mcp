//! Transport selection and capability probe for `ssh_rsync`.
//!
//! Chooses between the Wire and SFTP rsync transports: an explicit
//! selector is honoured, `Auto` probes the remote `rsync --version` and
//! prefers Wire at protocol 31 or newer, and the SFTP path gates the
//! Wire-only preservation flags through a cached capability probe. The
//! probe cache is per selector, so a host with millions of files pays
//! the round-trips once per session.

use crate::adapters::rsync::sftp::probe::SftpFeatures;
use crate::adapters::rsync::sftp::probe::probe as probe_sftp_features;
use crate::application::rsync_sync_request::RsyncSyncRequest;
use crate::application::rsync_transport_picked::RsyncTransportPicked;
use crate::application::rsync_transport_selection::RsyncTransportSelection;
use crate::domain::command_request::CommandRequest;
use crate::domain::error::DomainError;
use crate::domain::ids::SessionId;
use crate::ports::rsync_sftp_fs::RsyncSftpFsPort;
use crate::ports::ssh_client::SshClientPort;
use dashmap::DashMap;
use std::str;
use std::sync::Arc;

/// Chooses the rsync transport and caches the SFTP capability probe.
#[derive(Debug, Clone)]
pub(super) struct TransportSelector<Sfs, Ssh>
where
    Sfs: RsyncSftpFsPort + Send + Sync + 'static,
    Ssh: SshClientPort + Send + Sync + 'static,
{
    /// SFTP filesystem port driving the capability probe.
    sftp_fs: Arc<Sfs>,
    /// SSH client port driving the `rsync --version` probe.
    ssh: Arc<Ssh>,
    /// Per-session cache for the SFTP capability probe.
    cache: Arc<DashMap<SessionId, SftpFeatures>>,
}

impl<Sfs, Ssh> TransportSelector<Sfs, Ssh>
where
    Sfs: RsyncSftpFsPort + Send + Sync + 'static,
    Ssh: SshClientPort + Send + Sync + 'static,
{
    /// Wire the selector from the two probe ports.
    pub(super) fn new(ssh: Arc<Ssh>, sftp_fs: Arc<Sfs>) -> Self {
        Self {
            sftp_fs,
            ssh,
            cache: Arc::new(DashMap::new()),
        }
    }

    /// Resolve the requested transport, probing the remote when needed.
    ///
    /// # Errors
    ///
    /// Returns [`DomainError::RsyncVersionTooOld`] when Wire is forced or
    /// chosen by `Auto` but the remote rsync is missing or below v31.
    pub(super) async fn select_transport(
        &self,
        req: &RsyncSyncRequest,
    ) -> Result<RsyncTransportPicked, DomainError> {
        match req.transport {
            RsyncTransportSelection::Sftp => Ok(RsyncTransportPicked::Sftp),
            RsyncTransportSelection::Wire => self.guard_wire_capable(&req.session_id).await,
            RsyncTransportSelection::Auto => self.auto_select(&req.session_id).await,
        }
    }

    /// Probe the live SFTP server for capability flags, cache the
    /// result, and surface [`DomainError::SftpFeatureMissing`] when the
    /// caller asked for `preserve.symlinks` / `preserve.perms` against a
    /// server that refuses the underlying op (`SSH_FXP_SYMLINK` /
    /// `SSH_FXP_SETSTAT`).
    ///
    /// # Errors
    ///
    /// Returns [`DomainError::SftpFeatureMissing`] for an unsupported
    /// requested capability.
    pub(super) async fn guard_sftp_features(
        &self,
        req: &RsyncSyncRequest,
    ) -> Result<(), DomainError> {
        if !req.preserve_symlinks && !req.preserve_perms {
            return Ok(());
        }
        let features = self.probe_sftp_features(&req.session_id).await;
        if req.preserve_symlinks && !features.symlink_supported {
            return Err(DomainError::SftpFeatureMissing(
                "Remote SFTP server does not support symlink op; pass preserve.symlinks=false or use transport=Wire".to_string(),
            ));
        }
        if req.preserve_perms && !features.setstat_supported {
            return Err(DomainError::SftpFeatureMissing(
                "Remote SFTP server does not support setstat; pass preserve.perms=false or use transport=Wire".to_string(),
            ));
        }
        Ok(())
    }

    /// Run the SFTP capability probe for the given session, caching the
    /// result so subsequent `execute` calls against the same session
    /// reuse it.
    ///
    /// Only a genuine capability result (`ProbeOutcome::Ran`) is
    /// cached. An infrastructure failure to even run the probe (the
    /// scratch-dir `mkdir` itself failing) must never poison the cache
    /// with a false `nothing_supported` verdict — that would wrongly
    /// reject every later `ssh_rsync` call on the session with
    /// `SFTP_FEATURE_MISSING`. On infra failure this call still returns
    /// the pessimistic default for its own caller, but leaves the cache
    /// empty so the next call gets a fresh retry.
    async fn probe_sftp_features(&self, session_id: &SessionId) -> SftpFeatures {
        if let Some(cached) = self.cache.get(session_id) {
            return *cached.value();
        }
        let outcome = probe_sftp_features(&*self.sftp_fs, session_id).await;
        if outcome.should_cache() {
            self.cache.insert(session_id.clone(), outcome.features());
        }
        outcome.features()
    }

    async fn guard_wire_capable(
        &self,
        session_id: &SessionId,
    ) -> Result<RsyncTransportPicked, DomainError> {
        let caps = self.probe_remote(session_id).await?;
        match caps.rsync_protocol {
            Some(v) if v >= 31 => Ok(RsyncTransportPicked::Wire),
            Some(v) => Err(DomainError::RsyncVersionTooOld(format!(
                "remote rsync protocol={v}; need >= 31 (local advertises v32)"
            ))),
            None => Err(DomainError::RsyncVersionTooOld(
                "remote rsync missing or unparseable; install rsync >= 3.2.0 or pass transport=Sftp".to_string(),
            )),
        }
    }

    async fn auto_select(
        &self,
        session_id: &SessionId,
    ) -> Result<RsyncTransportPicked, DomainError> {
        let caps = self.probe_remote(session_id).await?;
        match caps.rsync_protocol {
            Some(v) if v >= 31 => Ok(RsyncTransportPicked::Wire),
            _ => Ok(RsyncTransportPicked::Sftp),
        }
    }

    async fn probe_remote(
        &self,
        session_id: &SessionId,
    ) -> Result<RemoteCapabilities, DomainError> {
        let request = CommandRequest::new(
            session_id.clone(),
            "which rsync >/dev/null 2>&1 && rsync --version 2>/dev/null | head -1 || echo MISSING"
                .to_string(),
        );
        let outcome = self.ssh.execute(request).await?;
        let stdout = str::from_utf8(&outcome.stdout).unwrap_or("");
        Ok(RemoteCapabilities {
            rsync_protocol: parse_rsync_protocol(stdout),
        })
    }
}

/// Parse the first line of `rsync --version` and pull the protocol
/// version number out of it. Returns `None` when the binary is missing
/// (`MISSING` sentinel) or the line cannot be parsed.
fn parse_rsync_protocol(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if trimmed == "MISSING" || trimmed.is_empty() {
        return None;
    }
    // Output shape: "rsync  version 3.2.7  protocol version 31"
    let after = trimmed.split("protocol version").nth(1)?;
    let token = after.split_whitespace().next()?;
    token.parse::<u32>().ok()
}

/// Probe of the remote `rsync --version` output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RemoteCapabilities {
    /// Parsed rsync protocol version. `None` means the binary is
    /// missing or the output could not be parsed.
    rsync_protocol: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::parse_rsync_protocol;

    #[test]
    fn parse_rsync_protocol_extracts_v31_from_canonical_line() {
        let raw = "rsync  version 3.2.7  protocol version 31\n";
        assert_eq!(parse_rsync_protocol(raw), Some(31));
    }

    #[test]
    fn parse_rsync_protocol_returns_none_for_missing() {
        assert_eq!(parse_rsync_protocol("MISSING"), None);
        assert_eq!(parse_rsync_protocol(""), None);
    }

    #[test]
    fn parse_rsync_protocol_returns_lower_for_old_rsync() {
        let raw = "rsync  version 3.0.9  protocol version 30";
        assert_eq!(parse_rsync_protocol(raw), Some(30));
    }
}
