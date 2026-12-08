//! Description of an rsync session start request handed across the port.

use crate::adapters::rsync::preserve_flags::PreserveFlags;
use crate::domain::ids::SessionId;
use crate::ports::rsync_direction::RsyncDirection;

/// Description of an rsync session start request handed across the port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RsyncStartRequest {
    /// Session that owns the russh channel.
    pub session_id: SessionId,
    /// Source path (local or `host:` prefixed). For `direction = Pull`
    /// this is the remote-side path the sender process walks. For
    /// `direction = Push` this is the local tree the host walks.
    pub src: String,
    /// Destination path (local or `host:` prefixed). For
    /// `direction = Pull` this is the local tree where the receiver
    /// drops downloaded files. For `direction = Push` this is the
    /// remote-side path the receiver writes into.
    pub dst: String,
    /// Direction of the sync. Defaults to [`RsyncDirection::Push`]
    /// so existing callers stay wire-compatible.
    pub direction: RsyncDirection,
    /// Slice 9 — `--delete`. When `true`, the receiver removes files in
    /// the destination tree that are absent from the source tree after
    /// the per-file transfer phase completes. Push direction passes the
    /// flag straight to `rsync --server`; pull direction post-walks the
    /// local destination tree against the flist.
    pub delete: bool,
    /// Slice 9 — attribute-preservation mask. The wire transport passes
    /// the matching short flags through to `rsync --server` and applies
    /// the same set of attributes locally on the receiver side. The SFTP
    /// transport keeps its own per-adapter mask (legacy plumbing) and
    /// merges this field into it on a per-call basis.
    pub preserve: PreserveFlags,
    /// Per-call `--dry-run` flag. When `true`, the SFTP transport
    /// short-circuits every destructive op into a `FileSkipped { reason:
    /// DryRun }` event without touching the destination tree. The wire
    /// transport passes the long flag straight to `rsync --server`.
    pub dry_run: bool,
    /// Per-call `--exclude=PATTERN` glob list (gitignore-style). The
    /// SFTP walker skips matching entries; the wire transport forwards
    /// the patterns to `rsync --server` via repeated `--exclude=` flags.
    pub exclude: Vec<String>,
    /// Per-call `--include=PATTERN` glob list. When non-empty, an
    /// include match overrides a matching exclude (rsync semantics).
    pub include: Vec<String>,
}

impl Default for RsyncStartRequest {
    /// Synthetic default used by test fixtures + the `..Default()`
    /// spread syntax. The session id is the empty string — production
    /// callers always overwrite it before passing the request to a
    /// transport adapter; the empty string would short-circuit at the
    /// session-not-found guard in the use case anyway.
    fn default() -> Self {
        Self {
            session_id: SessionId::new(String::new()),
            src: String::new(),
            dst: String::new(),
            direction: RsyncDirection::default(),
            delete: false,
            preserve: PreserveFlags::none(),
            dry_run: false,
            exclude: Vec::new(),
            include: Vec::new(),
        }
    }
}
