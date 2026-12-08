//! Bundle of every port the [`crate::application::rsync_sync::RsyncSyncUseCase::new`] constructor

use crate::ports::config::ConfigPort;
use crate::ports::id_generator::IdGeneratorPort;
use crate::ports::rsync_repo::RsyncRepository;
use crate::ports::rsync_sftp_fs::RsyncSftpFsPort;
use crate::ports::rsync_transport::RsyncTransportPort;
use crate::ports::session_repo::SessionRepository;
use crate::ports::ssh_client::SshClientPort;
use std::sync::Arc;

/// Bundle of every port the [`crate::application::rsync_sync::RsyncSyncUseCase::new`] constructor
/// requires.
///
/// Lives at the application boundary so the constructor signature
/// stays under the strict `too_many_arguments` Clippy threshold
/// (8 ports / 1 arg slot vs the previous 8 positional arguments).
#[derive(Debug, Clone)]
pub struct RsyncSyncDeps<W, Sf, Sfs, R, SR, Ssh, Idg, Cfg>
where
    W: RsyncTransportPort + 'static,
    Sf: RsyncTransportPort + 'static,
    Sfs: RsyncSftpFsPort + Send + Sync + 'static,
    R: RsyncRepository + 'static,
    SR: SessionRepository + Send + Sync + 'static,
    Ssh: SshClientPort + Send + Sync + 'static,
    Idg: IdGeneratorPort + 'static,
    Cfg: ConfigPort + 'static,
{
    /// Wire-compat transport adapter (rsync v31+; local advertises v32).
    pub wire: Arc<W>,
    /// SFTP fallback transport adapter.
    pub sftp: Arc<Sf>,
    /// SFTP filesystem port driving the capability probe (and shared
    /// with the SFTP transport in production wiring).
    pub sftp_fs: Arc<Sfs>,
    /// Rsync session repository.
    pub rsync_repo: Arc<R>,
    /// SSH session repository (used for the existing-session guard).
    pub sessions: Arc<SR>,
    /// SSH client port (drives the `rsync --version` probe).
    pub ssh: Arc<Ssh>,
    /// Id generator (mints rsync session ids on test fixtures).
    pub ids: Arc<Idg>,
    /// Config port (`rsync_limit`, etc.).
    pub config: Arc<Cfg>,
}
