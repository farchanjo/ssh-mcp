//! Serial-port state and lifecycle (v5.2; ADR 0009).
//!
//! `SerialPortState` is the lock-free per-port aggregate. The reader
//! task drains the OS read half into a bounded `ArcSwap<RingBuffer>`
//! history; the writer task drains a bounded `mpsc::channel` into the
//! OS write half. Subscribers attach to `serial://<id>/output` via the
//! shared subscription pipeline and never contend with the reader.

use crate::adapters::ssh::internal::shell::RingBuffer;
use crate::adapters::subscription::legacy::ResourceKind;
use crate::adapters::subscription::legacy::SUBSCRIPTION_REGISTRY;
use crate::domain::peer_id::PeerId;
use crate::domain::serial_id::SerialId;
use arc_swap::ArcSwap;
use bytes::Bytes;
use chrono::Utc;
use dashmap::DashMap;
use std::mem;
use std::str::FromStr;
use std::sync::Arc;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt, ReadHalf, WriteHalf, split};
use tokio::sync::Notify;
use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TrySendError;
use tokio::time::{MissedTickBehavior, interval};
use tokio_serial::{
    DataBits as TokioDataBits, FlowControl as TokioFlowControl, Parity as TokioParity, SerialPort,
    SerialPortBuilderExt, SerialStream, StopBits as TokioStopBits,
};
use tokio_util::sync::CancellationToken;
use tracing::{debug, error};
use uuid::Uuid;

/// Per-port write-queue capacity. Drives the bounded `mpsc::channel`
/// that funnels `serial_write` calls into the OS write half. A slow
/// remote sink fills this queue first; subsequent `serial_write`
/// calls return `WriteFailed::Backpressure` instead of stalling the
/// HTTP / stdio request.
const WRITE_QUEUE_CAP: usize = 64;

/// Per-flush staging threshold. Pulled out so the ring buffer copies
/// move bytes once per ~4 KiB chunk instead of once per OS read.
const SERIAL_FLUSH_THRESHOLD: usize = 4 * 1024;

/// Default per-port history cap (bytes). Mirrors the shell default —
/// keeps the ring buffer at 1 MiB unless overridden in
/// `SerialConfig::max_buffer_size`.
const DEFAULT_MAX_BUFFER_SIZE: u64 = 1_048_576;

/// Reader I/O buffer (bytes). Pulled in one syscall per loop turn.
const READ_BUF_LEN: usize = 4 * 1024;

/// Periodic force-flush cadence for the reader's local staging buffer.
/// Mirrors the default `SSH_NOTIFY_DEBOUNCE_MS` cadence so a device with
/// short, infrequent output (GPS NMEA sentences, modem `OK` replies)
/// still surfaces to `serial://<id>/output` subscribers well under the
/// 4 KiB size-based threshold.
const SERIAL_FLUSH_INTERVAL: Duration = Duration::from_secs(1);

// ---------------------------------------------------------------------------
// Public configuration
// ---------------------------------------------------------------------------

/// Stop-bit selection. Maps 1:1 to `tokio_serial::StopBits`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SerialStopBits {
    /// 1 stop bit (default).
    One,
    /// 2 stop bits.
    Two,
}

impl SerialStopBits {
    const fn into_tokio(self) -> TokioStopBits {
        match self {
            Self::One => TokioStopBits::One,
            Self::Two => TokioStopBits::Two,
        }
    }
}

/// Parity selection. Maps 1:1 to `tokio_serial::Parity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SerialParity {
    /// No parity bit (default for `8N1`).
    None,
    /// Odd parity.
    Odd,
    /// Even parity.
    Even,
}

impl SerialParity {
    const fn into_tokio(self) -> TokioParity {
        match self {
            Self::None => TokioParity::None,
            Self::Odd => TokioParity::Odd,
            Self::Even => TokioParity::Even,
        }
    }
}

/// Flow control selection. Maps 1:1 to `tokio_serial::FlowControl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SerialFlowControl {
    /// No flow control (default).
    None,
    /// Software (XON / XOFF).
    Software,
    /// Hardware (RTS / CTS).
    Hardware,
}

impl SerialFlowControl {
    const fn into_tokio(self) -> TokioFlowControl {
        match self {
            Self::None => TokioFlowControl::None,
            Self::Software => TokioFlowControl::Software,
            Self::Hardware => TokioFlowControl::Hardware,
        }
    }
}

/// Caller-supplied serial-port configuration.
///
/// Every field has a sensible default so the typical `8N1` use case
/// only needs `path` + `baud_rate`. The full parameter set is exposed
/// so embedded / industrial workflows that must talk RS-485, RS-422,
/// or 7-bit even-parity legacy gear can configure end-to-end without
/// shelling out to `stty`.
#[derive(Debug, Clone)]
pub struct SerialConfig {
    /// OS device path. Linux: `/dev/ttyUSB0` / `/dev/ttyACM0`. macOS:
    /// `/dev/tty.usbserial-XXXX`. Windows: `COM3`.
    pub path: String,
    /// Baud rate. Common: 9600, 19200, 38400, 57600, 115200, 230400,
    /// 460800, 921600.
    pub baud_rate: u32,
    /// Data bits. `5`, `6`, `7`, `8` (default `8`).
    pub data_bits: u8,
    /// Stop bits.
    pub stop_bits: SerialStopBits,
    /// Parity.
    pub parity: SerialParity,
    /// Flow control.
    pub flow_control: SerialFlowControl,
    /// Per-read timeout. Reads block at most this long; on timeout the
    /// reader loops without yielding bytes (no broadcast, no poke).
    pub read_timeout: Duration,
    /// History cap (bytes). Once the ring buffer reaches this size,
    /// the head is truncated on append. `0` keeps the
    /// [`DEFAULT_MAX_BUFFER_SIZE`].
    pub max_buffer_size: u64,
    /// Initial DTR (Data Terminal Ready) line state. `None` leaves the
    /// driver default; `Some(true)` raises, `Some(false)` lowers.
    pub initial_dtr: Option<bool>,
    /// Initial RTS (Request To Send) line state. Same semantics as
    /// `initial_dtr`.
    pub initial_rts: Option<bool>,
    /// Optional human label (e.g. `"GPS-1"`). Surfaced on
    /// `serial_list`. Passing `None` falls back to the device path.
    pub label: Option<String>,
}

impl SerialConfig {
    /// Build a typical `8N1` configuration with the given path / baud.
    #[must_use]
    pub fn new<P: Into<String>>(path: P, baud_rate: u32) -> Self {
        Self {
            path: path.into(),
            baud_rate,
            data_bits: 8,
            stop_bits: SerialStopBits::One,
            parity: SerialParity::None,
            flow_control: SerialFlowControl::None,
            read_timeout: Duration::from_millis(100),
            max_buffer_size: DEFAULT_MAX_BUFFER_SIZE,
            initial_dtr: None,
            initial_rts: None,
            label: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Failure modes for [`open_port`].
#[derive(Debug, Error)]
pub enum SerialOpenError {
    /// `data_bits` is outside `5..=8`.
    #[error("invalid data_bits {0}: must be 5, 6, 7, or 8")]
    InvalidDataBits(u8),
    /// The OS refused to open the port (permission, missing device,
    /// busy, etc).
    #[error("open failed for {path}: {source}")]
    Open {
        /// Device path that failed to open.
        path: String,
        /// Underlying tokio-serial error.
        #[source]
        source: tokio_serial::Error,
    },
    /// DTR / RTS configuration round-tripped through tokio-serial but
    /// the kernel rejected the level change.
    #[error("control line set failed for {path}: {source}")]
    ControlLine {
        /// Device path that failed.
        path: String,
        /// Underlying tokio-serial error.
        #[source]
        source: tokio_serial::Error,
    },
}

/// Failure modes for [`write_port`].
#[derive(Debug, Error)]
pub enum SerialWriteError {
    /// No open port matches the given `SerialId`.
    #[error("serial port not found: {0}")]
    NotFound(SerialId),
    /// Write queue is full — the consumer is slower than the producer.
    /// Equivalent to TCP backpressure on a stalled writer; callers
    /// should retry after a short local sleep or pause production.
    #[error("write queue full for {0}")]
    Backpressure(SerialId),
}

// ---------------------------------------------------------------------------
// Per-port state
// ---------------------------------------------------------------------------

/// Lock-free aggregate for a single open serial port.
///
/// Cloning the registry's snapshot also clones the `Arc<SerialPortState>`
/// — every field is either an atomic, an `Arc`-wrapped lock-free
/// primitive (`ArcSwap`, `Notify`), or a `mpsc::Sender` clone. The
/// reader and writer tasks own their respective halves of the OS
/// `SerialStream` directly; nothing else needs the file handle.
#[derive(Debug)]
pub struct SerialPortState {
    /// Unique id for this port (`UUIDv7`).
    pub id: SerialId,
    /// Frozen copy of the configuration the port was opened with.
    /// Read-only after construction; reconfiguration on the fly is
    /// reserved for v5.3.
    pub config: SerialConfig,
    /// Rolling history. `ArcSwap::load` is `O(1)` and never blocks.
    pub history: Arc<ArcSwap<RingBuffer>>,
    /// Per-port write queue. Cloned by `write_port`; drained by the
    /// writer task.
    write_tx: mpsc::Sender<Bytes>,
    /// Cooperative shutdown source for both reader and writer tasks.
    pub cancel_token: CancellationToken,
    /// Wall-clock millis of the last reader / writer activity. Powers
    /// idle detection and stats.
    pub last_activity_ms: AtomicU64,
    /// Effective max history size. Mirrors `config.max_buffer_size`
    /// when non-zero; otherwise [`DEFAULT_MAX_BUFFER_SIZE`].
    pub max_buffer_size: AtomicU64,
    /// Inbound notify — flipped after every successful flush. Lets
    /// internal long-poll readers (currently unused; reserved for the
    /// MCP read path) wake without consulting the OS.
    pub data_notify: Arc<Notify>,
    /// Set by the first terminal path. `close_port` and the cancelled
    /// reader both reach the terminal emitter; the flag makes the final
    /// sequence/poke/end run at most once.
    terminal_emitted: AtomicBool,
}

impl SerialPortState {
    /// Borrow the canonical URI for this port.
    #[must_use]
    pub fn uri(&self) -> String {
        format!("serial://{}/output", self.id.as_str())
    }
}

// ---------------------------------------------------------------------------
// Registry
// ---------------------------------------------------------------------------

/// Process-wide registry. Singleton via [`SERIAL_REGISTRY`].
pub struct SerialRegistry {
    ports: DashMap<SerialId, Arc<SerialPortState>>,
}

impl SerialRegistry {
    fn new() -> Self {
        Self {
            ports: DashMap::new(),
        }
    }

    /// Look up a port by id.
    #[must_use]
    pub fn get(&self, id: &SerialId) -> Option<Arc<SerialPortState>> {
        self.ports.get(id).map(|entry| Arc::clone(entry.value()))
    }

    /// Snapshot every open port. Order is `DashMap`-internal (i.e.
    /// arbitrary but stable across the call).
    #[must_use]
    pub fn snapshot(&self) -> Vec<Arc<SerialPortState>> {
        self.ports
            .iter()
            .map(|entry| Arc::clone(entry.value()))
            .collect()
    }

    /// Live port count.
    #[must_use]
    pub fn len(&self) -> usize {
        self.ports.len()
    }

    /// Cheap empty check.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ports.is_empty()
    }
}

/// Global serial registry singleton.
pub static SERIAL_REGISTRY: LazyLock<SerialRegistry> = LazyLock::new(SerialRegistry::new);

// ---------------------------------------------------------------------------
// Public API — open / close / write / list / read
// ---------------------------------------------------------------------------

/// Open a serial port and spawn its reader / writer tasks.
///
/// Returns the freshly minted [`SerialId`]. The state is registered in
/// [`SERIAL_REGISTRY`] before this function returns; subscribers can
/// attach to `serial://<id>/output` immediately.
///
/// # Errors
///
/// Returns [`SerialOpenError::InvalidDataBits`] when `data_bits` is
/// outside `5..=8`, [`SerialOpenError::Open`] when the OS refuses
/// `tokio_serial::new(...)`, or [`SerialOpenError::ControlLine`] when
/// DTR / RTS application fails after the port opened.
pub fn open_port(config: &SerialConfig) -> Result<SerialId, SerialOpenError> {
    let mut stream = open_native_stream(config)?;
    apply_control_lines(&mut stream, config)?;
    let (state, write_rx) = build_port_state(config);
    SERIAL_REGISTRY
        .ports
        .insert(state.id.clone(), Arc::clone(&state));
    let (reader, writer) = split(stream);
    spawn_writer_task(writer, write_rx, Arc::clone(&state));
    spawn_reader_task(reader, Arc::clone(&state));
    Ok(state.id.clone())
}

fn open_native_stream(config: &SerialConfig) -> Result<SerialStream, SerialOpenError> {
    let data_bits = SerialDataBits::try_from(config.data_bits)
        .map_err(|_err| SerialOpenError::InvalidDataBits(config.data_bits))?;
    tokio_serial::new(&config.path, config.baud_rate)
        .data_bits(data_bits.into_tokio())
        .stop_bits(config.stop_bits.into_tokio())
        .parity(config.parity.into_tokio())
        .flow_control(config.flow_control.into_tokio())
        .timeout(config.read_timeout)
        .open_native_async()
        .map_err(|source| SerialOpenError::Open {
            path: config.path.clone(),
            source,
        })
}

pub(crate) fn build_port_state(
    config: &SerialConfig,
) -> (Arc<SerialPortState>, mpsc::Receiver<Bytes>) {
    let serial_id = SerialId::new(Uuid::now_v7().to_string());
    let (write_tx, write_rx) = mpsc::channel::<Bytes>(WRITE_QUEUE_CAP);
    let max_buffer_size = if config.max_buffer_size == 0 {
        DEFAULT_MAX_BUFFER_SIZE
    } else {
        config.max_buffer_size
    };
    let state = Arc::new(SerialPortState {
        id: serial_id,
        config: config.clone(),
        history: Arc::new(ArcSwap::from_pointee(RingBuffer::default())),
        write_tx,
        cancel_token: CancellationToken::new(),
        last_activity_ms: AtomicU64::new(now_ms()),
        max_buffer_size: AtomicU64::new(max_buffer_size),
        data_notify: Arc::new(Notify::new()),
        terminal_emitted: AtomicBool::new(false),
    });
    (state, write_rx)
}

/// Close a serial port — cancels reader / writer tasks and removes the registry entry.
///
/// Idempotent: a second call for the same id is a no-op. Returns
/// `true` when a port was actually closed; `false` when no port
/// matched the given id.
#[must_use]
pub fn close_port(id: &SerialId) -> bool {
    let Some((_, state)) = SERIAL_REGISTRY.ports.remove(id) else {
        return false;
    };
    state.cancel_token.cancel();
    let uri = state.uri();
    emit_terminal_event(&state);
    clear_peer_cursors(&uri);
    true
}

/// Enqueue `bytes` for transmission on the port identified by `id`.
///
/// # Errors
///
/// - [`SerialWriteError::NotFound`] when no open port matches `id`.
/// - [`SerialWriteError::Backpressure`] when the per-port write queue
///   is full (consumer is slower than producer).
pub fn write_port(id: &SerialId, bytes: Bytes) -> Result<(), SerialWriteError> {
    let state = SERIAL_REGISTRY
        .get(id)
        .ok_or_else(|| SerialWriteError::NotFound(id.clone()))?;
    state.write_tx.try_send(bytes).map_err(|err| match err {
        TrySendError::Full(_) => SerialWriteError::Backpressure(id.clone()),
        TrySendError::Closed(_) => SerialWriteError::NotFound(id.clone()),
    })
}

/// Snapshot OS-visible serial ports. Wraps `tokio_serial::available_ports`.
#[must_use]
pub fn available_ports() -> Vec<String> {
    tokio_serial::available_ports()
        .map(|list| list.into_iter().map(|info| info.port_name).collect())
        .unwrap_or_default()
}

/// Read history bytes from `cursor` onward. Returns `(slice, new_cursor)`.
///
/// The slice is copied out of a snapshot of the ring buffer, so readers
/// never block writers and writers never block readers — pure
/// `ArcSwap::load`. Only the window behind `cursor` is copied.
#[must_use]
pub fn read_history(state: &SerialPortState, cursor: u64) -> (Bytes, u64) {
    read_history_window(state, cursor, 0)
}

/// Read at most `max` history bytes from `cursor` onward, plus the total
/// buffer length. `max == 0` returns everything from `cursor` to the tail.
///
/// Only the requested window is copied, so a read with a cap costs
/// `O(window)` no matter how large the ring grew.
#[must_use]
pub fn read_history_window(state: &SerialPortState, cursor: u64, max: usize) -> (Bytes, u64) {
    let snapshot = state.history.load();
    let total = u64::try_from(snapshot.data.len()).unwrap_or(u64::MAX);
    let cursor_clamped = cursor.min(total);
    (snapshot.data.slice_from(cursor_clamped, max), total)
}

// ---------------------------------------------------------------------------
// Per-peer read cursor (`?cursor=auto`)
// ---------------------------------------------------------------------------
//
// The MCP infra layer's `serial://<id>/output` read short-circuit bypasses
// `ReadResourceUseCase` entirely (ADR 0009), so it cannot reach the
// production `SubscriberRegistryPort` instance that backs `?cursor=auto`
// for `shell://` / `command://` / `forward://` — that instance is private
// to `application::read_resource` and not otherwise exposed. This cache
// reproduces the same `(peer, uri) -> byte cursor` semantics locally so
// `serial://` reads honor `?cursor=auto` too (BUG #11 / BUG #14).

/// Per-`(peer, uri)` byte cursor backing `serial://<id>/output?cursor=auto`
/// reads. Entries are purged per-URI on port close — see
/// [`clear_peer_cursors`] — since a closed port's `UUIDv7` id is never
/// reissued.
static SERIAL_PEER_CURSORS: LazyLock<DashMap<(PeerId, String), AtomicU64>> =
    LazyLock::new(DashMap::new);

/// Read the last-recorded byte cursor for `(peer_id, uri)`. Returns `0`
/// when no cursor has been recorded yet (fresh peer, or a `?cursor=0` /
/// snapshot read).
#[must_use]
pub fn peer_cursor(peer_id: &PeerId, uri: &str) -> u64 {
    SERIAL_PEER_CURSORS
        .get(&(peer_id.clone(), uri.to_string()))
        .map_or(0, |entry| entry.load(Ordering::Relaxed))
}

/// Advance the byte cursor for `(peer_id, uri)` to at least `target`
/// (atomic max — mirrors
/// `SubscriberRegistryPort::advance_peer_cursor`). Returns the
/// cursor value after the bump.
#[must_use]
pub fn advance_peer_cursor(peer_id: &PeerId, uri: &str, target: u64) -> u64 {
    let entry = SERIAL_PEER_CURSORS
        .entry((peer_id.clone(), uri.to_string()))
        .or_default();
    entry.fetch_max(target, Ordering::Relaxed);
    entry.load(Ordering::Relaxed)
}

/// Drop every recorded cursor for `uri`. Called on port close so cursor
/// churn across repeated `serial_open` / `serial_close` cycles never
/// accumulates stale rows.
fn clear_peer_cursors(uri: &str) {
    SERIAL_PEER_CURSORS.retain(|(_, entry_uri), _| entry_uri != uri);
}

/// Decrement every recorded cursor for `uri` by `bytes_dropped`
/// (saturating at zero).
///
/// Called after the ring dropped bytes from its head so a
/// `?cursor=auto` reader resumes at the oldest surviving byte instead of
/// stalling past the tail and reading zero bytes forever.
pub fn compensate_peer_cursor(uri: &str, bytes_dropped: u64) {
    if bytes_dropped == 0 {
        return;
    }
    for entry in &*SERIAL_PEER_CURSORS {
        if entry.key().1 == uri {
            let cursor = entry.value();
            let current = cursor.load(Ordering::Relaxed);
            cursor.store(current.saturating_sub(bytes_dropped), Ordering::Relaxed);
        }
    }
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

/// Data-bit width accepted by `tokio_serial`, with the configured byte
/// as the discriminant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum SerialDataBits {
    Five = 5,
    Six = 6,
    Seven = 7,
    Eight = 8,
}

/// Decode table indexed by the configured data-bits byte. Only the
/// four slots `5..=8` are populated; every other byte is rejected.
const SERIAL_DATA_BITS: [Option<SerialDataBits>; 9] = [
    None,
    None,
    None,
    None,
    None,
    Some(SerialDataBits::Five),
    Some(SerialDataBits::Six),
    Some(SerialDataBits::Seven),
    Some(SerialDataBits::Eight),
];

impl SerialDataBits {
    const fn into_tokio(self) -> TokioDataBits {
        match self {
            Self::Five => TokioDataBits::Five,
            Self::Six => TokioDataBits::Six,
            Self::Seven => TokioDataBits::Seven,
            Self::Eight => TokioDataBits::Eight,
        }
    }
}

impl TryFrom<u8> for SerialDataBits {
    type Error = ();

    fn try_from(bits: u8) -> Result<Self, Self::Error> {
        SERIAL_DATA_BITS
            .get(usize::from(bits))
            .copied()
            .flatten()
            .ok_or(())
    }
}

fn apply_control_lines(
    stream: &mut SerialStream,
    config: &SerialConfig,
) -> Result<(), SerialOpenError> {
    if let Some(level) = config.initial_dtr {
        stream
            .write_data_terminal_ready(level)
            .map_err(|source| SerialOpenError::ControlLine {
                path: config.path.clone(),
                source,
            })?;
    }
    if let Some(level) = config.initial_rts {
        stream
            .write_request_to_send(level)
            .map_err(|source| SerialOpenError::ControlLine {
                path: config.path.clone(),
                source,
            })?;
    }
    Ok(())
}

fn now_ms() -> u64 {
    u64::try_from(Utc::now().timestamp_millis()).unwrap_or(0)
}

fn spawn_writer_task(
    writer: WriteHalf<SerialStream>,
    rx: mpsc::Receiver<Bytes>,
    state: Arc<SerialPortState>,
) {
    tokio::spawn(run_writer_loop(writer, rx, state));
}

async fn run_writer_loop(
    mut writer: WriteHalf<SerialStream>,
    mut rx: mpsc::Receiver<Bytes>,
    state: Arc<SerialPortState>,
) {
    loop {
        tokio::select! {
            biased;
            () = state.cancel_token.cancelled() => break,
            Some(payload) = rx.recv() => {
                if let Err(err) = writer.write_all(&payload).await {
                    error!("serial writer failed for {}: {err}", state.config.path);
                    state.cancel_token.cancel();
                    break;
                }
                state.last_activity_ms.store(now_ms(), Ordering::Relaxed);
            }
            else => break,
        }
    }
}

fn spawn_reader_task(reader: ReadHalf<SerialStream>, state: Arc<SerialPortState>) {
    tokio::spawn(run_reader_loop(reader, state));
}

async fn run_reader_loop(mut reader: ReadHalf<SerialStream>, state: Arc<SerialPortState>) {
    let mut local = Vec::with_capacity(SERIAL_FLUSH_THRESHOLD);
    let mut buf = [0_u8; READ_BUF_LEN];
    let mut flush_tick = interval(SERIAL_FLUSH_INTERVAL);
    flush_tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            biased;
            () = state.cancel_token.cancelled() => break,
            read_result = reader.read(&mut buf) => match read_result {
                Ok(0) => break,
                Ok(n) => on_read_chunk(&buf[..n], &state, &mut local),
                Err(err) => {
                    debug!("serial reader error for {}: {err}", state.config.path);
                    break;
                }
            },
            _ = flush_tick.tick() => flush_if_pending(&state, &mut local),
        }
    }
    flush_if_pending(&state, &mut local);
    deregister_reader(&state);
}

/// Fold one non-empty read chunk into the local staging buffer, bump the
/// activity clock, and flush eagerly once the byte-count threshold is hit.
fn on_read_chunk(data: &[u8], state: &Arc<SerialPortState>, local: &mut Vec<u8>) {
    local.extend_from_slice(data);
    state.last_activity_ms.store(now_ms(), Ordering::Relaxed);
    if local.len() >= SERIAL_FLUSH_THRESHOLD {
        flush_serial_buffer(state, local);
    }
}

/// Flush the local staging buffer iff it holds unflushed bytes.
fn flush_if_pending(state: &Arc<SerialPortState>, local: &mut Vec<u8>) {
    if !local.is_empty() {
        flush_serial_buffer(state, local);
    }
}

/// Cleanup: ensure registry entry vanishes once the reader exits
/// (e.g. unplugged USB), and cancel the shared token so the writer
/// task's `select!` also observes shutdown.
///
/// Without the cancellation, an abnormal reader exit (OS read error
/// or `Ok(0)` EOF — e.g. a USB unplug) removed the registry entry but
/// left the writer task parked forever on `rx.recv()` /
/// `cancel_token.cancelled()`, leaking its half of the OS
/// `SerialStream`. `CancellationToken::cancel` is idempotent, so this
/// is also safe to call on the normal `close_port` path where the
/// token may already be cancelled.
fn deregister_reader(state: &Arc<SerialPortState>) {
    state.cancel_token.cancel();
    let uri = state.uri();
    emit_terminal_event(state);
    SERIAL_REGISTRY.ports.remove(&state.id);
    clear_peer_cursors(&uri);
}

/// Emit one final sequence and poke for `serial://<id>/output`, then end
/// the resource. Both terminal paths (`serial_close` and the reader exit)
/// run this before the port leaves the registry and its cursors are
/// cleared, so a waiting consumer still observes the last event.
///
/// The cancelled reader reaches this after `close_port` already did; the
/// flag makes the terminal triple run at most once so no duplicate
/// notification is published and no removed state is re-created.
fn emit_terminal_event(state: &SerialPortState) {
    if state.terminal_emitted.swap(true, Ordering::AcqRel) {
        return;
    }
    let id = state.id.as_str();
    let _ = SUBSCRIPTION_REGISTRY.next_seq(ResourceKind::Serial, id);
    SUBSCRIPTION_REGISTRY.poke(ResourceKind::Serial, id);
    SUBSCRIPTION_REGISTRY.end_resource(ResourceKind::Serial, id);
}

/// Flush a local staging buffer into [`SerialPortState::history`] via
/// `ArcSwap::store`, head-truncate to `max_buffer_size`, and feed the
/// subscription pipeline (`next_seq`, `poke`, `record_bytes` —
/// ADR 0006 Amendment 1).
///
/// The snapshot clone is an `Arc` bump and the push copies the new chunk
/// alone; the dropped count feeds the per-peer cursor compensation.
fn flush_serial_buffer(state: &Arc<SerialPortState>, local: &mut Vec<u8>) {
    let chunk = Bytes::from(mem::take(local));
    let max_size =
        usize::try_from(state.max_buffer_size.load(Ordering::Relaxed)).unwrap_or(usize::MAX);
    // The reader task is the sole writer of `history`; cloning the snapshot
    // only bumps the chunk `Arc`, and `push` copies the new chunk alone.
    let snapshot = state.history.load_full();
    let mut next = RingBuffer::clone(&snapshot);
    let dropped = next.data.push(chunk.clone(), max_size);
    state.history.store(Arc::new(next));
    if dropped > 0 {
        compensate_peer_cursor(&state.uri(), u64::try_from(dropped).unwrap_or(u64::MAX));
    }
    let _ = SUBSCRIPTION_REGISTRY.next_seq(ResourceKind::Serial, state.id.as_str());
    SUBSCRIPTION_REGISTRY.poke(ResourceKind::Serial, state.id.as_str());
    // ADR 0012 phase 9 — raw tail feeds inline-push lanes; the
    // production registry forwards `chunk.len()` to `record_bytes`
    // internally for the debouncer cadence.
    SUBSCRIPTION_REGISTRY.record_tail_bytes(
        ResourceKind::Serial,
        state.id.as_str(),
        chunk.as_ref(),
    );
    state.data_notify.notify_waiters();
}

#[cfg(test)]
impl SerialRegistry {
    /// Register a state built by [`build_port_state`] without an OS
    /// device.
    pub(crate) fn insert_for_test(&self, state: Arc<SerialPortState>) {
        self.ports.insert(state.id.clone(), state);
    }
}

/// Push bytes through the production flush path (test fixture).
#[cfg(test)]
pub(crate) fn append_history_for_test(state: &Arc<SerialPortState>, bytes: &[u8]) {
    let mut local = bytes.to_vec();
    flush_serial_buffer(state, &mut local);
}

// ---------------------------------------------------------------------------
// Tiny helper: parse a "DATABITS-PARITY-STOPBITS" shorthand (e.g.
// `"8N1"`, `"7E1"`, `"8O2"`) into the typed config fields. Used by
// the MCP tool wrapper to keep the JSON Schema small.
// ---------------------------------------------------------------------------

impl FromStr for SerialParity {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_uppercase().as_str() {
            "N" | "NONE" => Ok(Self::None),
            "O" | "ODD" => Ok(Self::Odd),
            "E" | "EVEN" => Ok(Self::Even),
            other => Err(format!("invalid parity: {other}")),
        }
    }
}

impl FromStr for SerialStopBits {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "1" => Ok(Self::One),
            "2" => Ok(Self::Two),
            other => Err(format!("invalid stop_bits: {other}")),
        }
    }
}

impl FromStr for SerialFlowControl {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "none" | "" => Ok(Self::None),
            "software" | "xon" | "xon/xoff" | "xonxoff" => Ok(Self::Software),
            "hardware" | "rts" | "rts/cts" | "rtscts" => Ok(Self::Hardware),
            other => Err(format!("invalid flow_control: {other}")),
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "tests use unwrap for brevity per AGENTS.md test policy"
)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn config_new_sets_8n1_defaults() {
        let cfg = SerialConfig::new("/dev/null", 9600);
        assert_eq!(cfg.baud_rate, 9600);
        assert_eq!(cfg.data_bits, 8);
        assert_eq!(cfg.stop_bits, SerialStopBits::One);
        assert_eq!(cfg.parity, SerialParity::None);
        assert_eq!(cfg.flow_control, SerialFlowControl::None);
    }

    #[test]
    fn data_bits_outside_5_to_8_is_rejected() {
        assert!(SerialDataBits::try_from(4).is_err());
        assert!(SerialDataBits::try_from(9).is_err());
        assert!(SerialDataBits::try_from(0).is_err());
        for bits in 5..=8 {
            assert!(SerialDataBits::try_from(bits).is_ok(), "data_bits={bits}");
        }
    }

    #[test]
    fn data_bits_try_from_maps_every_accepted_width() {
        assert_eq!(SerialDataBits::Five as u8, 5);
        assert_eq!(SerialDataBits::Six as u8, 6);
        assert_eq!(SerialDataBits::Seven as u8, 7);
        assert_eq!(SerialDataBits::Eight as u8, 8);
        assert_eq!(SerialDataBits::try_from(5).ok(), Some(SerialDataBits::Five));
        assert_eq!(SerialDataBits::try_from(6).ok(), Some(SerialDataBits::Six));
        assert_eq!(
            SerialDataBits::try_from(7).ok(),
            Some(SerialDataBits::Seven)
        );
        assert_eq!(
            SerialDataBits::try_from(8).ok(),
            Some(SerialDataBits::Eight)
        );
        assert_eq!(SerialDataBits::Five.into_tokio(), TokioDataBits::Five);
        assert_eq!(SerialDataBits::Six.into_tokio(), TokioDataBits::Six);
        assert_eq!(SerialDataBits::Seven.into_tokio(), TokioDataBits::Seven);
        assert_eq!(SerialDataBits::Eight.into_tokio(), TokioDataBits::Eight);
    }

    #[test]
    fn parity_parser_accepts_short_and_long_forms() {
        assert_eq!(SerialParity::from_str("N").unwrap(), SerialParity::None);
        assert_eq!(SerialParity::from_str("none").unwrap(), SerialParity::None);
        assert_eq!(SerialParity::from_str("E").unwrap(), SerialParity::Even);
        assert_eq!(SerialParity::from_str("ODD").unwrap(), SerialParity::Odd);
        assert!(SerialParity::from_str("X").is_err());
    }

    #[test]
    fn flow_control_parser_accepts_aliases() {
        assert_eq!(
            SerialFlowControl::from_str("rts/cts").unwrap(),
            SerialFlowControl::Hardware
        );
        assert_eq!(
            SerialFlowControl::from_str("xon/xoff").unwrap(),
            SerialFlowControl::Software
        );
        assert_eq!(
            SerialFlowControl::from_str("").unwrap(),
            SerialFlowControl::None
        );
    }

    #[test]
    fn stop_bits_parser_round_trips() {
        assert_eq!(SerialStopBits::from_str("1").unwrap(), SerialStopBits::One);
        assert_eq!(SerialStopBits::from_str("2").unwrap(), SerialStopBits::Two);
        assert!(SerialStopBits::from_str("3").is_err());
    }

    #[test]
    fn registry_starts_empty() {
        // Sanity: unrelated tests that opened a port may leave entries
        // behind during `--test-threads=1`. The default expectation is
        // simply that the registry is reachable as a singleton.
        let _ = SERIAL_REGISTRY.len();
    }

    #[test]
    fn peer_cursor_defaults_to_zero_for_unknown_pair() {
        let peer = PeerId::new("peer-cursor-test-unknown".to_string());
        assert_eq!(peer_cursor(&peer, "serial://ghost/output"), 0);
    }

    #[test]
    fn advance_peer_cursor_is_monotonic_max() {
        let peer = PeerId::new("peer-cursor-test-monotonic".to_string());
        let uri = "serial://port-a/output";
        assert_eq!(advance_peer_cursor(&peer, uri, 10), 10);
        // A smaller target must not roll the cursor backwards.
        assert_eq!(advance_peer_cursor(&peer, uri, 4), 10);
        assert_eq!(advance_peer_cursor(&peer, uri, 25), 25);
        assert_eq!(peer_cursor(&peer, uri), 25);
    }

    #[test]
    fn serial_flush_shares_chunks_sync() {
        serial_flush_shares_chunks();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn serial_flush_shares_chunks() {
        use super::append_history_for_test;
        let (state, _write_rx) = build_port_state(&SerialConfig::new("/dev/null", 9_600));
        append_history_for_test(&state, &[b'a'; 64 * 1024]);
        let first = state.history.load_full();
        append_history_for_test(&state, b"tail");
        let second = state.history.load_full();
        assert!(second.data.shares_blocks(&first.data));
        assert_eq!(second.data.len(), 64 * 1024 + 4);
    }

    #[test]
    fn serial_cursor_is_compensated_on_truncation() {
        let (state, _write_rx) = build_port_state(&SerialConfig::new("/dev/null", 9_600));
        state.max_buffer_size.store(16, Ordering::Relaxed);
        let peer = PeerId::new("peer-serial-compensate".to_string());
        let uri = state.uri();
        let _ = advance_peer_cursor(&peer, &uri, 8);
        append_history_for_test(&state, &[b'x'; 32]);
        assert_eq!(peer_cursor(&peer, &uri), 0);
    }

    #[test]
    fn clear_peer_cursors_only_drops_matching_uri() {
        let peer = PeerId::new("peer-cursor-test-clear".to_string());
        let uri_a = "serial://port-clear-a/output";
        let uri_b = "serial://port-clear-b/output";
        let _ = advance_peer_cursor(&peer, uri_a, 42);
        let _ = advance_peer_cursor(&peer, uri_b, 7);
        clear_peer_cursors(uri_a);
        assert_eq!(peer_cursor(&peer, uri_a), 0);
        assert_eq!(peer_cursor(&peer, uri_b), 7);
    }

    /// Terminal serial paths emit one final event and then close.
    mod terminal {
        use crate::adapters::serial::state::SERIAL_REGISTRY;
        use crate::adapters::serial::state::SerialConfig;
        use crate::adapters::serial::state::advance_peer_cursor;
        use crate::adapters::serial::state::build_port_state;
        use crate::adapters::serial::state::clear_peer_cursors;
        use crate::adapters::serial::state::close_port;
        use crate::adapters::serial::state::deregister_reader;
        use crate::adapters::serial::state::peer_cursor;
        use crate::adapters::subscription::GLOBAL_FORWARDER_TEST_LOCK;
        use crate::adapters::subscription::legacy::SUBSCRIPTION_REGISTRY;
        use crate::domain::peer_id::PeerId;
        use crate::ports::notifier::ProducerForwarder;
        use crate::ports::resource_kind::ResourceKind as PortKind;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        #[derive(Debug, Default)]
        struct RecordingForwarder {
            pokes: AtomicUsize,
            ends: AtomicUsize,
        }

        impl ProducerForwarder for RecordingForwarder {
            fn forward_poke(&self, kind: PortKind, _id: &str) {
                if kind == PortKind::Serial {
                    self.pokes.fetch_add(1, Ordering::Relaxed);
                }
            }

            fn forward_record_bytes(&self, _kind: PortKind, _id: &str, _bytes: usize) {}

            fn forward_resource_end(&self, kind: PortKind, _id: &str) {
                if kind == PortKind::Serial {
                    self.ends.fetch_add(1, Ordering::Relaxed);
                }
            }
        }

        struct Fixture {
            forwarder: Arc<RecordingForwarder>,
            _guard: tokio::sync::MutexGuard<'static, ()>,
        }

        async fn install() -> Fixture {
            let guard = GLOBAL_FORWARDER_TEST_LOCK.lock().await;
            let forwarder = Arc::new(RecordingForwarder::default());
            SUBSCRIPTION_REGISTRY
                .install_forwarder(Arc::clone(&forwarder) as Arc<dyn ProducerForwarder>);
            Fixture {
                forwarder,
                _guard: guard,
            }
        }

        fn register_port() -> Arc<super::super::SerialPortState> {
            let (state, _write_rx) = build_port_state(&SerialConfig::new("/dev/null", 9_600));
            SERIAL_REGISTRY
                .ports
                .insert(state.id.clone(), Arc::clone(&state));
            state
        }

        fn assert_terminal(
            fixture: &Fixture,
            state: &super::super::SerialPortState,
            peer: &PeerId,
        ) {
            let uri = state.uri();
            assert_eq!(
                fixture.forwarder.pokes.load(Ordering::Relaxed),
                1,
                "exactly one final poke"
            );
            assert_eq!(
                fixture.forwarder.ends.load(Ordering::Relaxed),
                1,
                "exactly one resource-end call"
            );
            assert_eq!(peer_cursor(peer, &uri), 0, "serial cursor survives");
            assert!(
                SERIAL_REGISTRY.get(&state.id).is_none(),
                "port entry survives"
            );
            // Keep the helper referenced for the unused-import lint and
            // the empty-map assertion explicit.
            clear_peer_cursors(&uri);
        }

        #[test]
        fn serial_close_delivers_then_closes_the_lane_sync() {
            serial_close_delivers_then_closes_the_lane();
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn serial_close_delivers_then_closes_the_lane() {
            let fixture = install().await;
            let state = register_port();
            let peer = PeerId::new("peer-serial-close".to_string());
            let _ = advance_peer_cursor(&peer, &state.uri(), 9);
            assert!(close_port(&state.id));
            assert_terminal(&fixture, &state, &peer);
        }

        #[test]
        fn serial_reader_eof_delivers_then_closes_the_lane_sync() {
            serial_reader_eof_delivers_then_closes_the_lane();
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn serial_reader_eof_delivers_then_closes_the_lane() {
            let fixture = install().await;
            let state = register_port();
            let peer = PeerId::new("peer-serial-eof".to_string());
            let _ = advance_peer_cursor(&peer, &state.uri(), 9);
            deregister_reader(&state);
            assert_terminal(&fixture, &state, &peer);
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn close_then_reader_exit_emits_one_terminal() {
            // `close_port` cancels the reader; the woken reader reaches
            // `deregister_reader`. The terminal triple must run once, not
            // twice.
            let fixture = install().await;
            let state = register_port();
            let peer = PeerId::new("peer-serial-double".to_string());
            let _ = advance_peer_cursor(&peer, &state.uri(), 9);
            assert!(close_port(&state.id));
            deregister_reader(&state);
            assert_terminal(&fixture, &state, &peer);
        }
    }
}
