//! SFTP fallback rsync transport (ADR 0011 Tier 2).
//!
//! Drives a recursive sync entirely through SFTP `readdir` + `stat` +
//! `read` + `write` + `setstat` — no remote helper required, works on
//! any host that exposes a working SFTP subsystem (which is every host
//! that already passes `ssh_upload`). Slower than the Wire transport
//! because every block crosses the wire (no rolling-checksum delta
//! sync), but universal.
//!
//! ## Pipeline (v7.0.0-alpha.3 first SFTP slice)
//!
//! 1. [`walker::SftpWalker`] enumerates the source + destination trees
//!    via [`crate::ports::rsync_sftp_fs::RsyncSftpFsPort::readdir`].
//! 2. [`comparator::compare_trees`] derives an ordered
//!    [`comparator::SyncAction`] list (mkdir / transfer / setstat /
//!    symlink / delete / skip).
//! 3. [`SftpExecutor`] applies the actions, emits
//!    [`crate::adapters::rsync::types::RsyncProgressEvent`] frames into
//!    an `mpsc::Sender`, honours bandwidth limits, dry-run, and cancel.
//!
//! The transport adapter ties the three together behind the
//! [`crate::ports::rsync_transport::RsyncTransportPort`] interface. It
//! buffers progress frames on a per-`RsyncId` lane so `recv_event`
//! drains them in order; closing a session cancels the pump task and
//! drops the lane.
//!
//! When the adapter is constructed without an [`RsyncSftpFsPort`]
//! (composition root not yet wired) every method returns the original
//! `RsyncProtocolError` "being implemented" stub so the public MCP
//! surface stays honest until the russh-sftp adapter is wired.

use crate::adapters::rsync::sftp::bwlimit::TokenBucket;
use crate::adapters::rsync::sftp::comparator::SyncAction;
use crate::adapters::rsync::sftp::comparator::{CompareOpts, Direction, compare_trees};
use crate::adapters::rsync::sftp::walker::{RsyncEntry, SftpWalker};
use crate::adapters::rsync::types::SkipReason;
use crate::adapters::rsync::types::{
    FileKind, PreserveFlags, RsyncProgressEvent, RsyncTransportKind,
};
use crate::domain::error::DomainError;
use crate::domain::ids::SessionId;
use crate::domain::rsync_ids::RsyncId;
use crate::domain::rsync_stats::RsyncStats;
use crate::ports::remote_dir_entry::RemoteDirEntry;
use crate::ports::remote_metadata::RemoteMetadata;
use crate::ports::rsync_sftp_fs::RsyncSftpFsPort;
use crate::ports::rsync_start_outcome::RsyncStartOutcome;
use crate::ports::rsync_start_request::RsyncStartRequest;
use crate::ports::rsync_transport::RsyncTransportPort;
use bytes::Bytes;
use dashmap::DashMap;
use globset::GlobSet;
use std::fmt;
use std::sync::Arc;
use tokio::sync::Mutex as AsyncMutex;
use tokio::sync::mpsc;
use tokio::sync::mpsc::{Receiver, Sender};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

#[cfg(any(test, feature = "test-fixtures"))]
pub mod fake;

pub mod bwlimit;
pub mod comparator;
pub mod probe;
pub mod walker;

const STUB_DETAIL: &str = "SFTP transport is being implemented; install rsync >= 3.2.0 on the remote and pass transport=Wire, or wait for the next slice";

const DEFAULT_LANE_CAPACITY: usize = 256;
const DEFAULT_FILE_LIST_LIMIT: u64 = 1_000_000;

/// Ordered glob patterns for the `--exclude` and `--include` filters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PatternList(Vec<String>);

impl PatternList {
    /// Whether the list carries no pattern.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Borrow the patterns in declaration order.
    #[must_use]
    pub fn as_slice(&self) -> &[String] {
        &self.0
    }
}

impl From<Vec<String>> for PatternList {
    fn from(patterns: Vec<String>) -> Self {
        Self(patterns)
    }
}

/// Per-session sync configuration carried by the transport.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SftpRsyncOpts {
    /// `--delete` — remove destination entries missing from source.
    pub delete: bool,
    /// `--dry-run` — every destructive op short-circuits to
    /// `FileSkipped { reason: DryRun }`.
    pub dry_run: bool,
    /// `--bwlimit` — bytes per second; `None` disables the limit.
    pub bwlimit_bps: Option<u64>,
    /// `--exclude` glob patterns (gitignore-style).
    pub excludes: PatternList,
    /// `--include` glob patterns; non-empty includes override matching
    /// excludes.
    pub includes: PatternList,
    /// File-list cap (`SSH_RSYNC_FILE_LIST_LIMIT`).
    pub file_list_limit: u64,
    /// Sync direction.
    pub direction: Direction,
    /// Attribute-preservation mask.
    pub preserve: PreserveFlags,
    /// `--checksum` flag — force full transfer even when size+mtime
    /// match. The SFTP transport does not have a delta path, so the
    /// flag merely suppresses the `Skip` arm.
    pub force_transfer: bool,
}

impl Default for SftpRsyncOpts {
    fn default() -> Self {
        Self {
            delete: false,
            dry_run: false,
            bwlimit_bps: None,
            excludes: PatternList::default(),
            includes: PatternList::default(),
            file_list_limit: DEFAULT_FILE_LIST_LIMIT,
            direction: Direction::Push,
            preserve: PreserveFlags::default(),
            force_transfer: false,
        }
    }
}

/// In-flight per-session state — the receiving end of the progress
/// lane, the cancel token, and the join handle for the pump task.
#[derive(Debug)]
struct LaneState {
    rx: AsyncMutex<Receiver<RsyncProgressEvent>>,
    cancel: CancellationToken,
    join: AsyncMutex<Option<JoinHandle<()>>>,
}

/// SFTP `RsyncTransportPort` adapter.
///
/// Generic over the `F: RsyncSftpFsPort` so the production wiring
/// injects a russh-sftp adapter while tests inject
/// [`crate::adapters::rsync::sftp::fake::FakeRsyncSftpFs`]. When the adapter is built via
/// [`Self::without_fs`] every transport method falls back to the
/// honest "being implemented" stub.
pub struct SftpRsyncTransport<F = NoopFs>
where
    F: RsyncSftpFsPort + 'static,
{
    fs: Option<Arc<F>>,
    opts: SftpRsyncOpts,
    lane_capacity: usize,
    /// Lock-free `DashMap<RsyncId, Arc<LaneState>>` — keyed lookups in
    /// `recv_event` / `close` never race against the spawn task.
    lanes: Arc<DashMap<RsyncId, Arc<LaneState>>>,
}

impl<F> fmt::Debug for SftpRsyncTransport<F>
where
    F: RsyncSftpFsPort + 'static,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SftpRsyncTransport")
            .field("has_fs", &self.fs.is_some())
            .field("lanes", &self.lanes.len())
            .finish_non_exhaustive()
    }
}

impl SftpRsyncTransport<NoopFs> {
    /// Build a stub adapter — every method returns the
    /// "being implemented" wire error. Kept so the composition root
    /// can wire the transport before the russh-sftp adapter lands in
    /// the next slice without churning the public surface.
    #[must_use]
    pub fn without_fs() -> Self {
        Self {
            fs: None,
            opts: SftpRsyncOpts::default(),
            lane_capacity: DEFAULT_LANE_CAPACITY,
            lanes: Arc::new(DashMap::new()),
        }
    }

    /// Backwards-compatible alias: the previous slice exposed
    /// `SftpRsyncTransport::new()` returning the stub. Keep that shape
    /// so the existing composition root and tests still compile.
    #[must_use]
    pub fn new() -> Self {
        Self::without_fs()
    }
}

impl Default for SftpRsyncTransport<NoopFs> {
    fn default() -> Self {
        Self::new()
    }
}

impl<F> SftpRsyncTransport<F>
where
    F: RsyncSftpFsPort + 'static,
{
    /// Build a fully-wired adapter.
    #[must_use]
    pub fn with_fs(fs: Arc<F>, opts: SftpRsyncOpts, lane_capacity: usize) -> Self {
        Self {
            fs: Some(fs),
            opts,
            lane_capacity: lane_capacity.max(1),
            lanes: Arc::new(DashMap::new()),
        }
    }

    /// Mint a fresh per-session [`LaneState`] backed by a `tokio::spawn`
    /// driving [`run_session`] to completion. Pulled out of the
    /// [`RsyncTransportPort::start_session`] body so that fn stays
    /// under the project's 30-line cognitive ceiling.
    ///
    /// Slice 9 — merges per-call `delete` + `preserve` from the
    /// [`RsyncStartRequest`] over the adapter-level `opts` baseline so
    /// that existing callers that mutate the adapter's `opts` at
    /// composition time keep their wiring unchanged for every other
    /// knob (excludes / includes / bwlimit / dry-run / file-list cap /
    /// direction / force-transfer).
    fn spawn_session_task(&self, fs: Arc<F>, request: RsyncStartRequest) -> Arc<LaneState> {
        let (tx, rx) = mpsc::channel(self.lane_capacity);
        let cancel = CancellationToken::new();
        let opts = merge_request_opts(&self.opts, &request);
        let cancel_for_task = cancel.clone();
        let RsyncStartRequest {
            session_id,
            src,
            dst,
            direction: _,
            delete: _,
            preserve: _,
            dry_run: _,
            exclude: _,
            include: _,
        } = request;
        let join = tokio::spawn(async move {
            run_session(fs, session_id, src, dst, opts, tx, cancel_for_task).await;
        });
        Arc::new(LaneState {
            rx: AsyncMutex::new(rx),
            cancel,
            join: AsyncMutex::new(Some(join)),
        })
    }
}

/// Merge per-call `RsyncStartRequest` flags over the adapter's
/// baseline [`SftpRsyncOpts`]. Per-call `dry_run` is OR'd with the
/// baseline so existing wirings that pre-set the flag keep working
/// while per-call requests can opt in dynamically. Non-empty
/// per-call exclude / include lists override the baseline.
fn merge_request_opts(base: &SftpRsyncOpts, request: &RsyncStartRequest) -> SftpRsyncOpts {
    let mut opts = base.clone();
    opts.delete = request.delete;
    opts.preserve = request.preserve;
    opts.dry_run = opts.dry_run || request.dry_run;
    if !request.exclude.is_empty() {
        opts.excludes = PatternList::from(request.exclude.clone());
    }
    if !request.include.is_empty() {
        opts.includes = PatternList::from(request.include.clone());
    }
    opts
}

impl<F> RsyncTransportPort for SftpRsyncTransport<F>
where
    F: RsyncSftpFsPort + 'static,
{
    async fn start_session(
        &self,
        request: RsyncStartRequest,
    ) -> Result<RsyncStartOutcome, DomainError> {
        let Some(fs) = self.fs.clone() else {
            return Err(DomainError::RsyncProtocolError(STUB_DETAIL.to_string()));
        };
        let rsync_id = RsyncId::new(format!("rs-{}", uuid::Uuid::now_v7().simple()));
        let lane = self.spawn_session_task(fs, request);
        self.lanes.insert(rsync_id.clone(), lane);
        Ok(RsyncStartOutcome {
            rsync_id,
            wire_transport: false,
        })
    }

    async fn recv_event(
        &self,
        rsync_id: &RsyncId,
    ) -> Result<Option<RsyncProgressEvent>, DomainError> {
        let Some(lane) = self.lanes.get(rsync_id).map(|kv| Arc::clone(kv.value())) else {
            return Ok(None);
        };
        let mut rx = lane.rx.lock().await;
        Ok(rx.recv().await)
    }

    async fn close(&self, rsync_id: &RsyncId) -> Result<(), DomainError> {
        let Some((_, lane)) = self.lanes.remove(rsync_id) else {
            return Ok(());
        };
        lane.cancel.cancel();
        let handle = {
            let mut slot = lane.join.lock().await;
            slot.take()
        };
        if let Some(handle) = handle {
            handle.abort();
            let _ = handle.await;
        }
        Ok(())
    }
}

async fn run_session<F>(
    fs: Arc<F>,
    session_id: SessionId,
    src_root: String,
    dst_root: String,
    opts: SftpRsyncOpts,
    tx: Sender<RsyncProgressEvent>,
    cancel: CancellationToken,
) where
    F: RsyncSftpFsPort + 'static,
{
    let Some(walked) = walk_both_trees(&fs, &session_id, &src_root, &dst_root, &opts, &tx).await
    else {
        return;
    };
    let plan = SyncPlan::new(&walked.src);
    announce_session_started(&tx, plan).await;
    let actions = compare_trees(
        &walked.src,
        &walked.dst,
        opts.direction,
        CompareOpts {
            delete: opts.delete,
            force_transfer: opts.force_transfer,
            preserve: opts.preserve,
        },
    );
    let wiring = ExecutorWiring {
        fs,
        src_root,
        dst_root,
        cancel,
        plan,
    };
    drive_executor(wiring, &session_id, &opts, &tx, &actions).await;
}

async fn announce_session_started(tx: &Sender<RsyncProgressEvent>, plan: SyncPlan) {
    let _ = tx
        .send(RsyncProgressEvent::SessionStarted {
            transport: RsyncTransportKind::Sftp,
            files_planned: plan.files_planned,
            bytes_planned: plan.bytes_planned,
        })
        .await;
}

struct WalkedTrees {
    src: Vec<RsyncEntry>,
    dst: Vec<RsyncEntry>,
}

async fn walk_both_trees<F>(
    fs: &Arc<F>,
    session_id: &SessionId,
    src_root: &str,
    dst_root: &str,
    opts: &SftpRsyncOpts,
    tx: &Sender<RsyncProgressEvent>,
) -> Option<WalkedTrees>
where
    F: RsyncSftpFsPort + 'static,
{
    let (excludes, includes) = build_filter_sets(opts, tx).await?;
    let walker = SftpWalker::new(Arc::clone(fs), excludes, includes, opts.file_list_limit);
    let src = match walker.walk(session_id, src_root).await {
        Ok(v) => v,
        Err(err) => {
            send_session_failed(tx, &err).await;
            return None;
        }
    };
    // Best-effort root-mkdir before walking the destination — when the
    // caller passes a fresh `dst` path the SFTP server has no row to
    // descend into, so the comparator would emit Mkdir actions for
    // every nested child but never for the root itself. The mkdir
    // here closes that gap; "path exists" failures are swallowed
    // because they are the happy path on a re-run.
    if !opts.dry_run {
        let _ = fs.mkdir(session_id, dst_root, 0o755).await;
    }
    let dst = walker.walk(session_id, dst_root).await.unwrap_or_default();
    Some(WalkedTrees { src, dst })
}

#[derive(Debug, Clone, Copy)]
struct SyncPlan {
    files_planned: u64,
    bytes_planned: u64,
}

impl SyncPlan {
    fn new(src_entries: &[RsyncEntry]) -> Self {
        let bytes_planned: u64 = src_entries
            .iter()
            .filter(|e| matches!(e.kind, FileKind::File))
            .map(|e| e.size)
            .sum();
        Self {
            files_planned: u64::try_from(src_entries.len()).unwrap_or(u64::MAX),
            bytes_planned,
        }
    }
}

async fn build_filter_sets(
    opts: &SftpRsyncOpts,
    tx: &Sender<RsyncProgressEvent>,
) -> Option<(GlobSet, GlobSet)> {
    let excludes = match walker::build_globset(opts.excludes.as_slice()) {
        Ok(set) => set,
        Err(err) => {
            let _ = tx
                .send(RsyncProgressEvent::SessionFailed {
                    code: "INVALID_GLOB".to_string(),
                    detail: err.to_string(),
                })
                .await;
            return None;
        }
    };
    let includes = match walker::build_globset(opts.includes.as_slice()) {
        Ok(set) => set,
        Err(err) => {
            let _ = tx
                .send(RsyncProgressEvent::SessionFailed {
                    code: "INVALID_GLOB".to_string(),
                    detail: err.to_string(),
                })
                .await;
            return None;
        }
    };
    Some((excludes, includes))
}

struct ExecutorWiring<F> {
    fs: Arc<F>,
    src_root: String,
    dst_root: String,
    cancel: CancellationToken,
    plan: SyncPlan,
}

async fn drive_executor<F>(
    wiring: ExecutorWiring<F>,
    session_id: &SessionId,
    opts: &SftpRsyncOpts,
    tx: &Sender<RsyncProgressEvent>,
    actions: &[SyncAction],
) where
    F: RsyncSftpFsPort + 'static,
{
    let plan = wiring.plan;
    let bwlimit = opts.bwlimit_bps.map(|bps| Arc::new(TokenBucket::new(bps)));
    let executor = SftpExecutor::new(
        wiring.fs,
        bwlimit,
        opts.dry_run,
        tx.clone(),
        wiring.cancel,
        wiring.src_root,
        wiring.dst_root,
    );
    let stats = match executor.execute(session_id, actions).await {
        Ok(s) => s,
        Err(err) => {
            send_session_failed(tx, &err).await;
            return;
        }
    };
    let _ = tx
        .send(RsyncProgressEvent::SyncCompleted {
            stats: build_final_stats(plan, stats),
        })
        .await;
}

const fn build_final_stats(plan: SyncPlan, stats: ExecutorStats) -> RsyncStats {
    RsyncStats {
        files_total: plan.files_planned,
        files_done: stats.files_done.saturating_add(stats.files_skipped),
        bytes_total: plan.bytes_planned,
        bytes_transferred: stats.bytes_transferred,
        bytes_skipped: plan.bytes_planned.saturating_sub(stats.bytes_transferred),
        files_deleted: stats.files_deleted,
        files_failed: stats.files_failed,
    }
}

async fn send_session_failed(tx: &Sender<RsyncProgressEvent>, err: &DomainError) {
    let _ = tx
        .send(RsyncProgressEvent::SessionFailed {
            code: error_code(err),
            detail: err.to_string(),
        })
        .await;
}

/// Translate a [`DomainError`] into the wire error code stamped on
/// `SessionFailed` / `FileFailed` events. Used by both the transport
/// adapter and the executor (via re-export) so the lookup table lives
/// in one place.
pub(super) fn error_code(err: &DomainError) -> String {
    error_code_primary(err)
        .or_else(|| error_code_fallback(err))
        .unwrap_or("INTERNAL")
        .to_string()
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "the helper is intentionally a partial lookup — every \
              non-listed variant falls through to the fallback table; \
              an exhaustive match here would duplicate the taxonomy in \
              two places without changing behaviour."
)]
const fn error_code_primary(err: &DomainError) -> Option<&'static str> {
    Some(match err {
        DomainError::Sftp(_) => "SFTP_ERROR",
        DomainError::SftpFeatureMissing(_) => "SFTP_FEATURE_MISSING",
        DomainError::RsyncFileListTooLarge { .. } => "RSYNC_FILE_LIST_TOO_LARGE",
        DomainError::Timeout(_) => "TIMEOUT",
        DomainError::Transport(_) => "TRANSPORT_ERROR",
        DomainError::RsyncProtocolError(_) => "RSYNC_PROTOCOL_ERROR",
        DomainError::RsyncPartialTransfer(_) => "RSYNC_PARTIAL_TRANSFER",
        DomainError::RsyncNotFound(_) => "RSYNC_NOT_FOUND",
        DomainError::RsyncVersionTooOld(_) => "RSYNC_VERSION_TOO_OLD",
        DomainError::Auth(_) => "AUTH",
        DomainError::ConnectFailed(_) => "CONNECT_FAILED",
        DomainError::PortInUse(_) => "PORT_IN_USE",
        DomainError::InvalidArgument(_) => "INVALID_ARGUMENT",
        _ => return None,
    })
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "fallback table — every non-listed variant collapses to the \
              caller's `INTERNAL` default; exhaustive enumeration would \
              duplicate the taxonomy with no behavioural change."
)]
const fn error_code_fallback(err: &DomainError) -> Option<&'static str> {
    match err {
        DomainError::SessionNotFound(_)
        | DomainError::CommandNotFound(_)
        | DomainError::ShellNotFound(_)
        | DomainError::TransferNotFound(_)
        | DomainError::ForwardNotFound(_)
        | DomainError::SerialNotFound(_)
        | DomainError::SubNotFound(_) => Some("NOT_FOUND"),
        _ => None,
    }
}

/// Marker type satisfying the generic bound on the stub transport.
///
/// The stub constructor [`SftpRsyncTransport::without_fs`] picks `NoopFs`
/// so the public surface keeps returning the honest "being implemented"
/// wire error before the production russh-sftp adapter lands. Trait
/// methods are unreachable in practice — `start_session` short-circuits
/// to the stub error before any other method is dispatched.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopFs;

impl RsyncSftpFsPort for NoopFs {
    async fn readdir(
        &self,
        _session_id: &SessionId,
        _path: &str,
    ) -> Result<Vec<RemoteDirEntry>, DomainError> {
        Err(DomainError::RsyncProtocolError(STUB_DETAIL.to_string()))
    }

    async fn lstat(
        &self,
        _session_id: &SessionId,
        _path: &str,
    ) -> Result<RemoteMetadata, DomainError> {
        Err(DomainError::RsyncProtocolError(STUB_DETAIL.to_string()))
    }

    async fn read_link(&self, _session_id: &SessionId, _path: &str) -> Result<String, DomainError> {
        Err(DomainError::RsyncProtocolError(STUB_DETAIL.to_string()))
    }

    async fn mkdir(
        &self,
        _session_id: &SessionId,
        _path: &str,
        _mode: u32,
    ) -> Result<(), DomainError> {
        Err(DomainError::RsyncProtocolError(STUB_DETAIL.to_string()))
    }

    async fn rmdir(&self, _session_id: &SessionId, _path: &str) -> Result<(), DomainError> {
        Err(DomainError::RsyncProtocolError(STUB_DETAIL.to_string()))
    }

    async fn remove_file(&self, _session_id: &SessionId, _path: &str) -> Result<(), DomainError> {
        Err(DomainError::RsyncProtocolError(STUB_DETAIL.to_string()))
    }

    async fn symlink(
        &self,
        _session_id: &SessionId,
        _target: &str,
        _link_path: &str,
    ) -> Result<(), DomainError> {
        Err(DomainError::RsyncProtocolError(STUB_DETAIL.to_string()))
    }

    async fn set_metadata(
        &self,
        _session_id: &SessionId,
        _path: &str,
        _meta: RemoteMetadata,
    ) -> Result<(), DomainError> {
        Err(DomainError::RsyncProtocolError(STUB_DETAIL.to_string()))
    }

    async fn read_chunk(
        &self,
        _session_id: &SessionId,
        _path: &str,
        _offset: u64,
        _len: usize,
    ) -> Result<Bytes, DomainError> {
        Err(DomainError::RsyncProtocolError(STUB_DETAIL.to_string()))
    }

    async fn write_chunk(
        &self,
        _session_id: &SessionId,
        _path: &str,
        _offset: u64,
        _data: Bytes,
    ) -> Result<(), DomainError> {
        Err(DomainError::RsyncProtocolError(STUB_DETAIL.to_string()))
    }
}

/// Bytes per `read_chunk` / `write_chunk` round (ADR 0010 transfer
/// chunk size).
pub const CHUNK_BYTES: usize = 32 * 1024;

/// Cluster of metadata fields the executor passes to
/// [`SftpExecutor::run_setstat`]. Exists so the function signature stays
/// under the strict 7-argument cap.
///
/// Every field is `Some` only when the comparator's [`PreserveFlags`]
/// mask requested it — a `None` field is never applied to the
/// destination, so metadata the caller opted out of stays untouched.
#[derive(Debug, Clone, Copy)]
struct SetstatArgs {
    mode: Option<u32>,
    mtime: Option<i64>,
    uid: Option<u32>,
    gid: Option<u32>,
}

/// Outcome of [`SftpExecutor::copy_chunks`] driving the chunked
/// upload loop. `Completed` carries the byte count; `Aborted` means
/// the helper already emitted the failure / cancel beacon.
enum ChunkLoopOutcome {
    Completed { bytes: u64 },
    Aborted,
}

struct ChunkPaths {
    src_abs: String,
    dst_abs: String,
}

enum ChunkStep {
    Continue,
    Done(ChunkLoopOutcome),
}

enum ChunkPull {
    Some(Bytes),
    Done(ChunkLoopOutcome),
}

/// Mutable state threaded through [`SftpExecutor::copy_chunks`].
struct ChunkLoopState {
    offset: u64,
    last_progress: u64,
    chunk_len: u64,
}

impl ChunkLoopState {
    fn new(_size: u64) -> Self {
        Self {
            offset: 0,
            last_progress: 0,
            chunk_len: u64::try_from(CHUNK_BYTES).unwrap_or(u64::MAX),
        }
    }

    fn advance(&mut self, chunk: &Bytes, stats: &mut ExecutorStats) {
        let written = u64::try_from(chunk.len()).unwrap_or(u64::MAX);
        self.offset = self.offset.saturating_add(written);
        stats.bytes_transferred = stats.bytes_transferred.saturating_add(written);
    }
}

/// Bytes between mid-file `FileProgress` beacons.
pub const PROGRESS_BYTES_THRESHOLD: u64 = 64 * 1024;

/// Aggregate counters surfaced once the executor finishes draining the
/// action list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExecutorStats {
    /// Files transferred end-to-end.
    pub files_done: u64,
    /// Files skipped without crossing the wire.
    pub files_skipped: u64,
    /// Files that failed mid-sync.
    pub files_failed: u64,
    /// Files / dirs deleted on the destination.
    pub files_deleted: u64,
    /// Bytes that crossed the wire.
    pub bytes_transferred: u64,
}

/// Drive an action list to completion.
#[derive(Debug)]
pub struct SftpExecutor<F> {
    fs: Arc<F>,
    bwlimit: Option<Arc<TokenBucket>>,
    dry_run: bool,
    progress_tx: Sender<RsyncProgressEvent>,
    cancel: CancellationToken,
    /// Where new files are written / read on the remote (the absolute
    /// destination root).
    dst_root: String,
    /// Where existing files are read from on the remote (the absolute
    /// source root). For Push the executor copies bytes from the local
    /// filesystem and ignores this; for Pull the executor reads from
    /// here and writes locally. The first slice ships Push-only and
    /// reads from `src_root` via the same SFTP port (treats it as
    /// "remote bytes" when no local FS is wired).
    src_root: String,
}

impl<F> SftpExecutor<F>
where
    F: RsyncSftpFsPort + 'static,
{
    /// Wire a fresh executor.
    #[must_use]
    pub const fn new(
        fs: Arc<F>,
        bwlimit: Option<Arc<TokenBucket>>,
        dry_run: bool,
        progress_tx: Sender<RsyncProgressEvent>,
        cancel: CancellationToken,
        src_root: String,
        dst_root: String,
    ) -> Self {
        Self {
            fs,
            bwlimit,
            dry_run,
            progress_tx,
            cancel,
            dst_root,
            src_root,
        }
    }

    /// Drive the supplied action list to completion.
    ///
    /// # Errors
    ///
    /// Per-action errors are surfaced as `FileFailed` events and the
    /// executor moves on. The method itself only returns
    /// [`DomainError`] on cancellation or fatal infrastructure faults
    /// (lane closed before the `SyncCompleted` event fires).
    pub async fn execute(
        &self,
        session_id: &SessionId,
        actions: &[SyncAction],
    ) -> Result<ExecutorStats, DomainError> {
        let mut stats = ExecutorStats::default();
        for action in actions {
            if self.cancel.is_cancelled() {
                break;
            }
            self.run_action(session_id, action, &mut stats).await;
        }
        Ok(stats)
    }

    async fn run_action(
        &self,
        session_id: &SessionId,
        action: &SyncAction,
        stats: &mut ExecutorStats,
    ) {
        match action {
            SyncAction::Skip { rel_path } => self.handle_skip(rel_path, stats).await,
            SyncAction::Mkdir { rel_path, mode } => {
                self.run_mkdir(session_id, rel_path, *mode, stats).await;
            }
            SyncAction::Transfer { rel_path, size } => {
                self.run_transfer(session_id, rel_path, *size, stats).await;
            }
            SyncAction::Symlink { rel_path, target } => {
                self.run_symlink(session_id, rel_path, target, stats).await;
            }
            SyncAction::Setstat { .. } => {
                self.dispatch_setstat(session_id, action, stats).await;
            }
            SyncAction::Delete { rel_path, is_dir } => {
                self.run_delete(session_id, rel_path, *is_dir, stats).await;
            }
        }
    }

    async fn handle_skip(&self, rel_path: &str, stats: &mut ExecutorStats) {
        stats.files_skipped = stats.files_skipped.saturating_add(1);
        self.send(RsyncProgressEvent::FileSkipped {
            rel_path: rel_path.to_string(),
            reason: SkipReason::SizeMatch,
        })
        .await;
    }

    async fn dispatch_setstat(
        &self,
        session_id: &SessionId,
        action: &SyncAction,
        stats: &mut ExecutorStats,
    ) {
        if let SyncAction::Setstat {
            rel_path,
            mode,
            mtime,
            uid,
            gid,
        } = action
        {
            let args = SetstatArgs {
                mode: *mode,
                mtime: *mtime,
                uid: *uid,
                gid: *gid,
            };
            self.run_setstat(session_id, rel_path, args, stats).await;
        }
    }

    async fn run_mkdir(
        &self,
        session_id: &SessionId,
        rel_path: &str,
        mode: u32,
        stats: &mut ExecutorStats,
    ) {
        if self.dry_run {
            self.send_skip(rel_path, stats).await;
            return;
        }
        let abs = join_root(&self.dst_root, rel_path);
        if let Err(err) = self.fs.mkdir(session_id, &abs, mode).await {
            self.report_failure(rel_path, &err, stats).await;
        }
    }

    async fn run_transfer(
        &self,
        session_id: &SessionId,
        rel_path: &str,
        size: u64,
        stats: &mut ExecutorStats,
    ) {
        if self.dry_run {
            self.send_skip(rel_path, stats).await;
            return;
        }
        self.send(RsyncProgressEvent::FileStarted {
            rel_path: rel_path.to_string(),
            bytes_total: size,
        })
        .await;
        let outcome = self.copy_chunks(session_id, rel_path, size, stats).await;
        match outcome {
            ChunkLoopOutcome::Completed { bytes } => {
                stats.files_done = stats.files_done.saturating_add(1);
                self.send(RsyncProgressEvent::FileCompleted {
                    rel_path: rel_path.to_string(),
                    bytes_transferred: bytes,
                    bytes_skipped: 0,
                })
                .await;
            }
            ChunkLoopOutcome::Aborted => {}
        }
    }

    async fn copy_chunks(
        &self,
        session_id: &SessionId,
        rel_path: &str,
        size: u64,
        counters: &mut ExecutorStats,
    ) -> ChunkLoopOutcome {
        let paths = ChunkPaths {
            src_abs: join_root(&self.src_root, rel_path),
            dst_abs: join_root(&self.dst_root, rel_path),
        };
        let mut chunk_state = ChunkLoopState::new(size);
        loop {
            if let Some(outcome) = self
                .guard_loop(rel_path, &chunk_state, size, counters)
                .await
            {
                return outcome;
            }
            match self
                .step_chunk(
                    session_id,
                    &paths,
                    &mut chunk_state,
                    size,
                    rel_path,
                    counters,
                )
                .await
            {
                ChunkStep::Continue => {}
                ChunkStep::Done(outcome) => return outcome,
            }
        }
    }

    async fn guard_loop(
        &self,
        rel_path: &str,
        chunk_state: &ChunkLoopState,
        size: u64,
        counters: &mut ExecutorStats,
    ) -> Option<ChunkLoopOutcome> {
        if self.cancel.is_cancelled() {
            self.report_cancel(rel_path, counters).await;
            return Some(ChunkLoopOutcome::Aborted);
        }
        let remaining = size.saturating_sub(chunk_state.offset);
        if remaining == 0 {
            return Some(ChunkLoopOutcome::Completed {
                bytes: chunk_state.offset,
            });
        }
        None
    }

    async fn step_chunk(
        &self,
        session_id: &SessionId,
        paths: &ChunkPaths,
        chunk_state: &mut ChunkLoopState,
        size: u64,
        rel_path: &str,
        counters: &mut ExecutorStats,
    ) -> ChunkStep {
        let chunk = match self
            .pull_chunk(session_id, paths, chunk_state, size, rel_path, counters)
            .await
        {
            ChunkPull::Some(chunk) => chunk,
            ChunkPull::Done(outcome) => return ChunkStep::Done(outcome),
        };
        if !self
            .write_one_chunk(
                session_id,
                &paths.dst_abs,
                chunk_state.offset,
                chunk.clone(),
                rel_path,
                counters,
            )
            .await
        {
            return ChunkStep::Done(ChunkLoopOutcome::Aborted);
        }
        chunk_state.advance(&chunk, counters);
        self.maybe_emit_progress(rel_path, chunk_state, size).await;
        ChunkStep::Continue
    }

    async fn pull_chunk(
        &self,
        session_id: &SessionId,
        paths: &ChunkPaths,
        chunk_state: &ChunkLoopState,
        size: u64,
        rel_path: &str,
        counters: &mut ExecutorStats,
    ) -> ChunkPull {
        let want = size
            .saturating_sub(chunk_state.offset)
            .min(chunk_state.chunk_len);
        match self
            .read_chunk_at(
                session_id,
                &paths.src_abs,
                chunk_state.offset,
                want,
                rel_path,
                counters,
            )
            .await
        {
            Some(c) if c.is_empty() => ChunkPull::Done(ChunkLoopOutcome::Completed {
                bytes: chunk_state.offset,
            }),
            Some(c) => ChunkPull::Some(c),
            None => ChunkPull::Done(ChunkLoopOutcome::Aborted),
        }
    }

    async fn write_one_chunk(
        &self,
        session_id: &SessionId,
        dst_abs: &str,
        offset: u64,
        chunk: Bytes,
        rel_path: &str,
        stats: &mut ExecutorStats,
    ) -> bool {
        if let Some(bw) = &self.bwlimit {
            bw.take(u64::try_from(chunk.len()).unwrap_or(u64::MAX))
                .await;
        }
        match self
            .fs
            .write_chunk(session_id, dst_abs, offset, chunk)
            .await
        {
            Ok(()) => true,
            Err(err) => {
                self.report_failure(rel_path, &err, stats).await;
                false
            }
        }
    }

    async fn maybe_emit_progress(
        &self,
        rel_path: &str,
        state: &mut ChunkLoopState,
        bytes_total: u64,
    ) {
        if state.offset.saturating_sub(state.last_progress) >= PROGRESS_BYTES_THRESHOLD {
            self.send(RsyncProgressEvent::FileProgress {
                rel_path: rel_path.to_string(),
                bytes_done: state.offset,
                bytes_total,
            })
            .await;
            state.last_progress = state.offset;
        }
    }

    async fn read_chunk_at(
        &self,
        session_id: &SessionId,
        abs_path: &str,
        offset: u64,
        want: u64,
        rel_path: &str,
        stats: &mut ExecutorStats,
    ) -> Option<Bytes> {
        match self
            .fs
            .read_chunk(
                session_id,
                abs_path,
                offset,
                usize::try_from(want).unwrap_or(usize::MAX),
            )
            .await
        {
            Ok(chunk) => Some(chunk),
            Err(err) => {
                self.report_failure(rel_path, &err, stats).await;
                None
            }
        }
    }

    async fn report_cancel(&self, rel_path: &str, stats: &mut ExecutorStats) {
        stats.files_failed = stats.files_failed.saturating_add(1);
        self.send(RsyncProgressEvent::FileFailed {
            rel_path: rel_path.to_string(),
            code: "CANCELLED".to_string(),
            detail: "transfer cancelled mid-flight".to_string(),
        })
        .await;
    }

    async fn run_symlink(
        &self,
        session_id: &SessionId,
        rel_path: &str,
        target: &str,
        stats: &mut ExecutorStats,
    ) {
        if self.dry_run {
            self.send_skip(rel_path, stats).await;
            return;
        }
        let abs = join_root(&self.dst_root, rel_path);
        if let Err(err) = self.fs.symlink(session_id, target, &abs).await {
            self.send(RsyncProgressEvent::FileFailed {
                rel_path: rel_path.to_string(),
                code: "SFTP_FEATURE_MISSING".to_string(),
                detail: format!("symlink rejected by remote: {err}"),
            })
            .await;
            stats.files_failed = stats.files_failed.saturating_add(1);
        }
    }

    async fn run_setstat(
        &self,
        session_id: &SessionId,
        rel_path: &str,
        args: SetstatArgs,
        stats: &mut ExecutorStats,
    ) {
        if self.dry_run {
            return;
        }
        let abs = join_root(&self.dst_root, rel_path);
        // `None` fields collapse to the `0` skip-sentinel both SFTP
        // adapters honour (`meta_to_attrs` in production, the
        // fake's merge) — a field the caller opted out of via
        // PreserveFlags is never re-applied to the destination.
        let meta = RemoteMetadata {
            size: 0,
            mode: args.mode.unwrap_or(0),
            mtime: args.mtime.unwrap_or(0),
            uid: args.uid.unwrap_or(0),
            gid: args.gid.unwrap_or(0),
            is_dir: false,
            is_symlink: false,
        };
        if let Err(err) = self.fs.set_metadata(session_id, &abs, meta).await {
            // Setstat failures are non-fatal — surface as FileFailed
            // tagged with SFTP_FEATURE_MISSING so the LLM host knows the
            // bytes landed but the metadata did not.
            self.send(RsyncProgressEvent::FileFailed {
                rel_path: rel_path.to_string(),
                code: "SFTP_FEATURE_MISSING".to_string(),
                detail: format!("setstat rejected by remote: {err}"),
            })
            .await;
            stats.files_failed = stats.files_failed.saturating_add(1);
        }
    }

    async fn run_delete(
        &self,
        session_id: &SessionId,
        rel_path: &str,
        is_dir: bool,
        stats: &mut ExecutorStats,
    ) {
        if self.dry_run {
            self.send_skip(rel_path, stats).await;
            return;
        }
        let abs = join_root(&self.dst_root, rel_path);
        let outcome = if is_dir {
            self.fs.rmdir(session_id, &abs).await
        } else {
            self.fs.remove_file(session_id, &abs).await
        };
        match outcome {
            Ok(()) => {
                stats.files_deleted = stats.files_deleted.saturating_add(1);
            }
            Err(err) => self.report_failure(rel_path, &err, stats).await,
        }
    }

    async fn send_skip(&self, rel_path: &str, stats: &mut ExecutorStats) {
        stats.files_skipped = stats.files_skipped.saturating_add(1);
        self.send(RsyncProgressEvent::FileSkipped {
            rel_path: rel_path.to_string(),
            reason: SkipReason::DryRun,
        })
        .await;
    }

    async fn report_failure(&self, rel_path: &str, err: &DomainError, stats: &mut ExecutorStats) {
        stats.files_failed = stats.files_failed.saturating_add(1);
        self.send(RsyncProgressEvent::FileFailed {
            rel_path: rel_path.to_string(),
            code: error_code(err),
            detail: err.to_string(),
        })
        .await;
    }

    async fn send(&self, event: RsyncProgressEvent) {
        // Fire-and-forget — closed lanes are a normal cancel signal.
        let _ = self.progress_tx.send(event).await;
    }
}

fn join_root(root: &str, rel: &str) -> String {
    if rel.is_empty() {
        root.to_string()
    } else if root.ends_with('/') {
        format!("{root}{rel}")
    } else {
        format!("{root}/{rel}")
    }
}

/// Drain the bytes a [`Bytes`] hides behind the `Buf` trait. Kept here
/// so the executor body stays free of `Buf` boilerplate.
#[allow(dead_code, reason = "reserved for the next slice's local-fs pull path")]
fn drain_bytes(b: &Bytes) -> Vec<u8> {
    b.to_vec()
}

#[cfg(test)]
mod tests {
    use super::{
        DEFAULT_LANE_CAPACITY, NoopFs, PatternList, STUB_DETAIL, SftpRsyncOpts, SftpRsyncTransport,
    };
    use super::{SftpExecutor, SyncAction};
    use crate::adapters::rsync::sftp::Direction;
    use crate::adapters::rsync::sftp::fake::FakeRsyncSftpFs;
    use crate::adapters::rsync::types::PreserveFlags;
    use crate::adapters::rsync::types::RsyncProgressEvent;
    use crate::adapters::rsync::types::RsyncTransportKind;
    use crate::adapters::rsync::types::SkipReason;
    use crate::domain::error::DomainError;
    use crate::domain::ids::SessionId;
    use crate::domain::rsync_ids::RsyncId;
    use crate::ports::rsync_direction::RsyncDirection;
    use crate::ports::rsync_start_request::RsyncStartRequest;
    use crate::ports::rsync_transport::RsyncTransportPort;
    use std::sync::Arc;
    use std::time::Duration;
    use tokio::sync::mpsc;
    use tokio::time::timeout;
    use tokio_util::sync::CancellationToken;

    fn start_request() -> RsyncStartRequest {
        RsyncStartRequest {
            session_id: SessionId::new("s-1".to_string()),
            src: "/src".to_string(),
            dst: "/dst".to_string(),
            direction: RsyncDirection::Push,
            ..RsyncStartRequest::default()
        }
    }

    fn opts() -> SftpRsyncOpts {
        SftpRsyncOpts {
            delete: false,
            dry_run: false,
            bwlimit_bps: None,
            excludes: PatternList::default(),
            includes: PatternList::default(),
            file_list_limit: 1_000,
            direction: Direction::Push,
            preserve: PreserveFlags::none(),
            force_transfer: false,
        }
    }

    #[tokio::test]
    async fn stub_constructor_returns_being_implemented_error() {
        let t: SftpRsyncTransport<NoopFs> = SftpRsyncTransport::<NoopFs>::without_fs();
        let err = t.start_session(start_request()).await.expect_err("err");
        match err {
            DomainError::RsyncProtocolError(msg) => {
                assert_eq!(msg, STUB_DETAIL);
                assert!(msg.contains("SFTP transport"));
                assert!(msg.contains("being implemented"));
            }
            other => panic!("expected RsyncProtocolError, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn close_is_idempotent_on_unknown_id() {
        let t: SftpRsyncTransport<NoopFs> = SftpRsyncTransport::<NoopFs>::without_fs();
        t.close(&RsyncId::new("nope".to_string()))
            .await
            .expect("idempotent");
    }

    #[tokio::test]
    async fn live_pipeline_emits_session_started_then_completed() {
        let fs = FakeRsyncSftpFs::new();
        fs.put_dir("/src", 0o755);
        fs.put_dir("/dst", 0o755);
        fs.put_file("/src/a.txt", b"hello", 0o644, 100);
        let t = SftpRsyncTransport::<FakeRsyncSftpFs>::with_fs(
            Arc::new(fs.clone()),
            opts(),
            DEFAULT_LANE_CAPACITY,
        );
        let outcome = t.start_session(start_request()).await.expect("start");
        let mut events = Vec::new();
        for _ in 0..32 {
            match timeout(Duration::from_secs(2), t.recv_event(&outcome.rsync_id)).await {
                Ok(Ok(Some(event))) => {
                    let stop = matches!(
                        event,
                        RsyncProgressEvent::SyncCompleted { .. }
                            | RsyncProgressEvent::SessionFailed { .. }
                    );
                    events.push(event);
                    if stop {
                        break;
                    }
                }
                _ => break,
            }
        }
        // Must see SessionStarted as the first event and SyncCompleted last.
        assert!(matches!(
            events.first(),
            Some(RsyncProgressEvent::SessionStarted {
                transport: RsyncTransportKind::Sftp,
                ..
            })
        ));
        assert!(matches!(
            events.last(),
            Some(RsyncProgressEvent::SyncCompleted { .. })
        ));
        // The destination must carry the seeded file.
        assert_eq!(
            fs.get_file("/dst/a.txt"),
            Some(bytes::Bytes::from_static(b"hello"))
        );
        t.close(&outcome.rsync_id).await.expect("close");
    }

    #[tokio::test]
    async fn dry_run_pipeline_does_not_touch_destination() {
        let fs = FakeRsyncSftpFs::new();
        fs.put_dir("/src", 0o755);
        fs.put_dir("/dst", 0o755);
        fs.put_file("/src/a.txt", b"hello", 0o644, 100);
        let mut o = opts();
        o.dry_run = true;
        let t = SftpRsyncTransport::<FakeRsyncSftpFs>::with_fs(
            Arc::new(fs.clone()),
            o,
            DEFAULT_LANE_CAPACITY,
        );
        let outcome = t.start_session(start_request()).await.expect("start");
        // Drain events until SyncCompleted.
        for _ in 0..32 {
            match timeout(Duration::from_secs(2), t.recv_event(&outcome.rsync_id)).await {
                Ok(Ok(Some(RsyncProgressEvent::SyncCompleted { .. }))) => break,
                Ok(Ok(Some(_))) => {}
                _ => break,
            }
        }
        assert!(fs.get_file("/dst/a.txt").is_none());
        t.close(&outcome.rsync_id).await.expect("close");
    }

    fn s() -> SessionId {
        SessionId::new("sess-x".to_string())
    }

    async fn drain_events(rx: &mut mpsc::Receiver<RsyncProgressEvent>) -> Vec<RsyncProgressEvent> {
        let mut out = Vec::new();
        while let Ok(event) = rx.try_recv() {
            out.push(event);
        }
        out
    }

    #[tokio::test]
    async fn skip_action_emits_file_skipped_event() {
        let fs = Arc::new(FakeRsyncSftpFs::new());
        let (tx, mut rx) = mpsc::channel(8);
        let exec = SftpExecutor::new(
            Arc::clone(&fs),
            None,
            false,
            tx,
            CancellationToken::new(),
            "/src".to_string(),
            "/dst".to_string(),
        );
        let stats = exec
            .execute(
                &s(),
                &[SyncAction::Skip {
                    rel_path: "a.txt".to_string(),
                }],
            )
            .await
            .expect("execute ok");
        assert_eq!(stats.files_skipped, 1);
        let events = drain_events(&mut rx).await;
        assert!(matches!(
            events[0],
            RsyncProgressEvent::FileSkipped {
                reason: SkipReason::SizeMatch,
                ..
            }
        ));
    }

    #[tokio::test]
    async fn dry_run_skips_every_destructive_action() {
        let fs = Arc::new(FakeRsyncSftpFs::new());
        fs.put_dir("/src", 0o755);
        fs.put_dir("/dst", 0o755);
        fs.put_file("/src/a.txt", b"hello", 0o644, 0);
        let (tx, _rx) = mpsc::channel(8);
        let exec = SftpExecutor::new(
            Arc::clone(&fs),
            None,
            true,
            tx,
            CancellationToken::new(),
            "/src".to_string(),
            "/dst".to_string(),
        );
        let stats = exec
            .execute(
                &s(),
                &[SyncAction::Transfer {
                    rel_path: "a.txt".to_string(),
                    size: 5,
                }],
            )
            .await
            .expect("ok");
        assert_eq!(stats.files_done, 0);
        assert_eq!(stats.files_skipped, 1);
        // Destination must remain untouched.
        assert!(fs.get_file("/dst/a.txt").is_none());
    }

    #[tokio::test]
    async fn transfer_copies_bytes_from_src_to_dst() {
        let fs = Arc::new(FakeRsyncSftpFs::new());
        fs.put_dir("/src", 0o755);
        fs.put_dir("/dst", 0o755);
        fs.put_file("/src/a.txt", b"hello world", 0o644, 0);
        let (tx, mut rx) = mpsc::channel(16);
        let exec = SftpExecutor::new(
            Arc::clone(&fs),
            None,
            false,
            tx,
            CancellationToken::new(),
            "/src".to_string(),
            "/dst".to_string(),
        );
        let stats = exec
            .execute(
                &s(),
                &[SyncAction::Transfer {
                    rel_path: "a.txt".to_string(),
                    size: 11,
                }],
            )
            .await
            .expect("ok");
        assert_eq!(stats.files_done, 1);
        assert_eq!(stats.bytes_transferred, 11);
        assert_eq!(
            fs.get_file("/dst/a.txt"),
            Some(bytes::Bytes::from_static(b"hello world"))
        );
        let events = drain_events(&mut rx).await;
        let last = events.last().expect("events");
        assert!(matches!(last, RsyncProgressEvent::FileCompleted { .. }));
    }

    #[tokio::test]
    async fn cancel_short_circuits_action_loop() {
        let fs = Arc::new(FakeRsyncSftpFs::new());
        fs.put_dir("/src", 0o755);
        fs.put_dir("/dst", 0o755);
        fs.put_file("/src/a.txt", b"hello", 0o644, 0);
        let (tx, _rx) = mpsc::channel(16);
        let cancel = CancellationToken::new();
        cancel.cancel();
        let exec = SftpExecutor::new(
            Arc::clone(&fs),
            None,
            false,
            tx,
            cancel,
            "/src".to_string(),
            "/dst".to_string(),
        );
        let stats = exec
            .execute(
                &s(),
                &[SyncAction::Transfer {
                    rel_path: "a.txt".to_string(),
                    size: 5,
                }],
            )
            .await
            .expect("ok");
        assert_eq!(stats.files_done, 0);
        assert!(fs.get_file("/dst/a.txt").is_none());
    }

    #[tokio::test]
    async fn delete_removes_file_on_destination() {
        let fs = Arc::new(FakeRsyncSftpFs::new());
        fs.put_dir("/dst", 0o755);
        fs.put_file("/dst/old.txt", b"old", 0o644, 0);
        let (tx, _rx) = mpsc::channel(8);
        let exec = SftpExecutor::new(
            Arc::clone(&fs),
            None,
            false,
            tx,
            CancellationToken::new(),
            "/src".to_string(),
            "/dst".to_string(),
        );
        let stats = exec
            .execute(
                &s(),
                &[SyncAction::Delete {
                    rel_path: "old.txt".to_string(),
                    is_dir: false,
                }],
            )
            .await
            .expect("ok");
        assert_eq!(stats.files_deleted, 1);
        assert!(fs.get_file("/dst/old.txt").is_none());
    }

    #[tokio::test]
    async fn symlink_failure_emits_feature_missing_file_failed() {
        let fs = Arc::new(FakeRsyncSftpFs::new());
        fs.put_dir("/dst", 0o755);
        fs.fail_symlink();
        let (tx, mut rx) = mpsc::channel(8);
        let exec = SftpExecutor::new(
            Arc::clone(&fs),
            None,
            false,
            tx,
            CancellationToken::new(),
            "/src".to_string(),
            "/dst".to_string(),
        );
        let stats = exec
            .execute(
                &s(),
                &[SyncAction::Symlink {
                    rel_path: "lnk".to_string(),
                    target: "../t".to_string(),
                }],
            )
            .await
            .expect("ok");
        assert_eq!(stats.files_failed, 1);
        let events = drain_events(&mut rx).await;
        let last = events.last().expect("events");
        match last {
            RsyncProgressEvent::FileFailed { code, .. } => {
                assert_eq!(code, "SFTP_FEATURE_MISSING");
            }
            other => panic!("expected FileFailed, got {other:?}"),
        }
    }
}
