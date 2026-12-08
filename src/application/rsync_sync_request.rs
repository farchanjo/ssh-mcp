//! Inbound DTO for `ssh_rsync`.

use crate::application::rsync_transport_selection::RsyncTransportSelection;
use crate::domain::ids::SessionId;

#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "field-by-field 1:1 mirror of the rsync feature flag matrix the inbound DTO carries; collapsing into a bitmask would lose rust-doc parity with the DTO and obscure the capability gates the use case fires."
)]
pub struct RsyncSyncRequest {
    /// `SESSION_ID` returned from `ssh_connect`.
    pub session_id: SessionId,
    /// Source path (local or `host:` prefixed).
    pub src: String,
    /// Destination path (local or `host:` prefixed).
    pub dst: String,
    /// Caller-supplied transport selector.
    pub transport: RsyncTransportSelection,
    /// Caller asked the SFTP path to preserve hardlinks (`-H`).
    /// First slice routes hardlinks through `transport=Wire`; the
    /// SFTP path returns `SftpFeatureMissing` when this flag is set.
    pub preserve_hardlinks: bool,
    /// Caller asked for delta-sync semantics (`-c` style). The SFTP
    /// path always copies whole blocks; delta requires Wire today.
    pub delta_sync: bool,
    /// Caller asked the SFTP path to preserve symbolic links (`-l`).
    /// Routed through the [`crate::adapters::rsync::sftp::probe::SftpFeatures`] probe — when the probe
    /// reports `symlink_supported = false` the use case returns
    /// `SftpFeatureMissing`.
    pub preserve_symlinks: bool,
    /// Caller asked the SFTP path to preserve POSIX mode bits (`-p`).
    /// Routed through the [`crate::adapters::rsync::sftp::probe::SftpFeatures`] probe — when the probe
    /// reports `setstat_supported = false` the use case returns
    /// `SftpFeatureMissing`.
    pub preserve_perms: bool,
    /// Slice 9 — preserve modification time (`-t`). Wire transport
    /// applies via `std::fs::FileTimes` post-rename; SFTP transport
    /// inherits its existing `setstat` plumbing.
    pub preserve_mtime: bool,
    /// Slice 9 — `--delete`. Push direction passes the long flag to
    /// `rsync --server`; pull direction post-walks the local
    /// destination tree against the flist after the per-file phase.
    pub delete: bool,
    /// `-n` / `--dry-run` — both transports short-circuit every
    /// destructive op into a `FileSkipped { reason: DryRun }` event
    /// without touching the destination tree.
    pub dry_run: bool,
    /// `--exclude=PATTERN` — gitignore-style exclude glob list.
    pub exclude: Vec<String>,
    /// `--include=PATTERN` — overrides matching `--exclude`.
    pub include: Vec<String>,
    /// ADR 0003 lifecycle binding flag — auto-release the rsync
    /// session when the last subscriber detaches.
    pub release_when_no_subs: bool,
}
