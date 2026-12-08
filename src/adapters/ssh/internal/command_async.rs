//! Asynchronous SSH command execution, PTY setup and output collection.
//!
//! Owns the collect loop, the cancellation and timeout handling and the
//! PTY shell helpers. Connection setup and authentication live in
//! [`crate::adapters::ssh::internal::client`]; the synchronous path lives
//! in [`crate::adapters::ssh::internal::command`].

use crate::adapters::config::internal::command_buffer_cap;
use crate::adapters::ssh::internal::async_command::OutputBuffer;
use crate::adapters::ssh::internal::async_command::OutputChunk;
use crate::adapters::ssh::internal::async_command_status::AsyncCommandStatus;
use crate::adapters::ssh::internal::running_command::RunningCommand;
use crate::adapters::ssh::internal::session::SshClientHandler;
use crate::adapters::subscription::legacy::ResourceKind;
use crate::adapters::subscription::legacy::SUBSCRIPTION_REGISTRY;
use crate::domain::error::DomainError;
use bytes::Bytes;
use russh::ChannelMsg;
use russh::{Channel, client};
use std::fmt;
use std::mem;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::time;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

/// Execute a command asynchronously on an SSH session.
///
/// This function runs in a background task and collects output incrementally
/// into the lock-free state stored in `RunningCommand`. Subscribers see
/// updates two ways:
///
/// - `command.output_history` (`ArcSwap<OutputBuffer>`) holds the latest
///   snapshot for new readers and recovery from broadcast lag.
/// - `command.output_tx` broadcasts each delta as `OutputChunk`, terminating
///   with `OutputChunk::Closed(exit_code)`.
pub async fn exec_command_async(
    handle: Arc<client::Handle<SshClientHandler>>,
    command_text: String,
    timeout: Duration,
    command: Arc<RunningCommand>,
) {
    let Some(mut channel) = open_async_channel(&handle, &command).await else {
        return;
    };

    if exec_async_command(&channel, &command_text, &command).await == Err(()) {
        return;
    }

    run_cancel_timeout(&mut channel, &command_text, timeout, &command).await;
}

/// Open a session channel for async command execution.
///
/// Returns `None` and sets the error/status if the channel cannot be opened.
///
/// Retries transient `ConnectFailed` errors with short backoff. OpenSSH's
/// default `MaxSessions=10` can refuse new channels under rapid
/// `execute+cancel` bursts because the server needs a small window to
/// reclaim channel slots after a `CHANNEL_CLOSE`. The retry loop lets the
/// client wait for slot reclamation instead of surfacing a transient
/// failure as a permanent `Failed` command.
async fn open_async_channel(
    handle: &Arc<client::Handle<SshClientHandler>>,
    command: &Arc<RunningCommand>,
) -> Option<Channel<client::Msg>> {
    const MAX_ATTEMPTS: u32 = 25;
    let mut attempt = 0_u32;
    loop {
        if command.cancel_token.is_cancelled() {
            finish_open_channel(command, AsyncCommandStatus::Cancelled);
            return None;
        }
        attempt += 1;
        match handle.channel_open_session().await {
            Ok(ch) => {
                if attempt > 1 {
                    info!("channel_open_session succeeded on attempt {attempt}");
                }
                return Some(ch);
            }
            Err(e) => {
                if handle_open_error(command, attempt, MAX_ATTEMPTS, &e).await {
                    return None;
                }
            }
        }
    }
}

/// Broadcast a channel close + status update for [`open_async_channel`].
fn finish_open_channel(command: &Arc<RunningCommand>, status: AsyncCommandStatus) {
    broadcast_close(command, None);
    let _ = command.status_tx.send(status);
}

/// Returns `true` when the caller should stop (channel ultimately failed
/// or got cancelled), `false` when the caller should retry.
async fn handle_open_error(
    command: &Arc<RunningCommand>,
    attempt: u32,
    max_attempts: u32,
    err: &russh::Error,
) -> bool {
    let msg = err.to_string();
    warn!("channel_open_session attempt {attempt} failed: {msg}");
    if is_transient_open(err) && attempt < max_attempts {
        if wait_with_cancel(&command.cancel_token, attempt).await {
            finish_open_channel(command, AsyncCommandStatus::Cancelled);
            return true;
        }
        return false;
    }
    let _ = command.error.set(format!("Failed to open channel: {err}"));
    finish_open_channel(command, AsyncCommandStatus::Failed);
    true
}

/// Classify a `channel_open_session` error as transient (slot may reopen soon).
///
/// The decision reads the typed error and never its rendered text, so a
/// `reason` string supplied by the peer cannot decide a retry. OpenSSH
/// surfaces `MaxSessions` exhaustion as `ConnectFailed` /
/// `Administratively prohibited`, and `RESOURCE_SHORTAGE` is the RFC label
/// for a peer out of slots; all three are transient.
pub(super) const fn is_transient_open(err: &russh::Error) -> bool {
    matches!(
        err,
        russh::Error::ChannelOpenFailure(
            russh::ChannelOpenFailure::ConnectFailed
                | russh::ChannelOpenFailure::AdministrativelyProhibited
                | russh::ChannelOpenFailure::ResourceShortage
        )
    )
}

/// Sleep the exponential backoff for `attempt`, or return `true` if cancelled.
async fn wait_with_cancel(cancel_token: &CancellationToken, attempt: u32) -> bool {
    const BASE_BACKOFF_MS: u64 = 100;
    const MAX_BACKOFF_MS: u64 = 1_000;
    let step = BASE_BACKOFF_MS.saturating_mul(u64::from(1_u32 << (attempt - 1)));
    let wait_ms = step.min(MAX_BACKOFF_MS);
    tokio::select! {
        () = cancel_token.cancelled() => true,
        () = time::sleep(Duration::from_millis(wait_ms)) => false,
    }
}

/// Execute a command on an async channel.
///
/// Returns `Err(())` and sets the error/status if the command cannot be executed.
async fn exec_async_command(
    channel: &Channel<client::Msg>,
    command_text: &str,
    command: &Arc<RunningCommand>,
) -> Result<(), ()> {
    if let Err(e) = channel.exec(true, command_text).await {
        let _ = command.error.set(format!("Failed to execute command: {e}"));
        broadcast_close(command, None);
        let _ = command.status_tx.send(AsyncCommandStatus::Failed);
        return Err(());
    }
    Ok(())
}

/// Terminal reason [`collect_async_output`] stopped reading the channel.
enum CollectStop {
    /// Channel closed normally; carries the observed exit code (if any).
    Completed(Option<i32>),
    /// The command's cancellation token fired.
    Cancelled,
    /// The per-command timeout elapsed.
    TimedOut,
}

/// Run async output collection with cancellation and timeout support.
///
/// Cancellation and timeout are handled *inside* [`collect_async_output`] so
/// that its staging buffers are always flushed before the collector returns —
/// dropping the collector future mid-`select!` (the previous design) silently
/// discarded up to `FLUSH_THRESHOLD - 1` already-received bytes.
async fn run_cancel_timeout(
    channel: &mut Channel<client::Msg>,
    command_text: &str,
    timeout: Duration,
    command: &Arc<RunningCommand>,
) {
    match collect_async_output(channel, command, timeout).await {
        CollectStop::Completed(code) => {
            if let Some(c) = code {
                let _ = command.exit_code.set(c);
            }
            let _ = channel.close().await;
            broadcast_close(command, code);
            let _ = command.status_tx.send(AsyncCommandStatus::Completed);
        }
        CollectStop::Cancelled => handle_cancellation(channel, command_text, command).await,
        CollectStop::TimedOut => handle_timeout(channel, command_text, timeout, command).await,
    }
}

/// Handle async command cancellation.
///
/// Sends `CHANNEL_CLOSE`, then drains inbound messages until the server
/// acknowledges the close (bounded by timeout), and finally pauses briefly
/// so OpenSSH can reclaim the channel slot before the next
/// `channel_open_session` call on the same SSH session.
///
/// Under rapid `execute + cancel` bursts this pacing prevents
/// `MaxSessions` exhaustion: without it, the next open lands on the
/// server before the `CHANNEL_CLOSE` is fully applied and the server
/// refuses with `ConnectFailed` / `Administratively prohibited`.
async fn handle_cancellation(
    channel: &mut Channel<client::Msg>,
    command_text: &str,
    command: &Arc<RunningCommand>,
) {
    warn!("Async command cancelled: {command_text}");
    let _ = channel.close().await;
    // Drain inbound messages until the server acknowledges the close.
    // Generous timeout so a slow server doesn't leave us guessing whether
    // the channel slot has actually been released.
    let drain = async {
        loop {
            match channel.wait().await {
                Some(ChannelMsg::Close | ChannelMsg::Eof) | None => break,
                Some(_) => {}
            }
        }
    };
    let _ = time::timeout(Duration::from_secs(2), drain).await;
    broadcast_close(command, None);
    let _ = command.status_tx.send(AsyncCommandStatus::Cancelled);
}

/// Handle async command timeout.
async fn handle_timeout(
    channel: &Channel<client::Msg>,
    command_text: &str,
    timeout: Duration,
    command: &Arc<RunningCommand>,
) {
    warn!("Async command timed out after {timeout:?}: {command_text}");
    command.timed_out.store(true, Ordering::SeqCst);
    let _ = channel.close().await;
    broadcast_close(command, None);
    let _ = command.status_tx.send(AsyncCommandStatus::Completed);
}

/// Run one PTY-setup step (`channel_open_session` / `request_pty` /
/// `request_shell`) bounded by `dur`. Elapsed maps to
/// [`DomainError::Timeout`] so a stalled remote sshd fails the caller fast
/// instead of hanging the `ssh_shell_open` request indefinitely; a russh-level
/// error maps to [`DomainError::Transport`] as before.
async fn timeout_step<T, E, F>(dur: Duration, fut: F, step_name: &str) -> Result<T, DomainError>
where
    F: Future<Output = Result<T, E>>,
    E: fmt::Display,
{
    time::timeout(dur, fut)
        .await
        .map_err(|_elapsed| {
            DomainError::Timeout(format!("PTY {step_name} timed out after {dur:?}"))
        })?
        .map_err(|e| DomainError::Transport(format!("Failed to {step_name}: {e}")))
}

/// Open a PTY channel with an interactive shell.
///
/// Allocates a pseudo-terminal and starts a shell on the remote server.
/// Returns a pair of channels: one for reading output, one for writing input.
///
/// Each of the three sequential steps (channel open, PTY request, shell
/// request) is bounded by `channel_open_timeout` — a stalled remote sshd
/// hangs no longer than that, surfacing [`DomainError::Timeout`] instead of
/// blocking the caller forever.
///
/// # Arguments
///
/// * `handle` - Shared handle to the SSH session
/// * `term` - Terminal type (e.g., "xterm", "vt100", "ansi")
/// * `cols` - Terminal width in columns
/// * `rows` - Terminal height in rows
/// * `channel_open_timeout` - Per-step bound applied to each of the three
///   sequential awaits below
///
/// # Returns
///
/// * `Ok(channel)` - The SSH channel with PTY and shell allocated
/// * `Err(DomainError::Timeout)` - A step did not complete within
///   `channel_open_timeout`
/// * `Err(DomainError::Transport)` - PTY or shell request failed
pub async fn open_pty_shell(
    handle: &Arc<client::Handle<SshClientHandler>>,
    term: &str,
    cols: u32,
    rows: u32,
    channel_open_timeout: Duration,
) -> Result<Channel<client::Msg>, DomainError> {
    let channel = timeout_step(
        channel_open_timeout,
        handle.channel_open_session(),
        "open channel",
    )
    .await?;

    timeout_step(
        channel_open_timeout,
        channel.request_pty(true, term, cols, rows, 0, 0, &[]),
        "request PTY",
    )
    .await?;

    timeout_step(
        channel_open_timeout,
        channel.request_shell(true),
        "request shell",
    )
    .await?;

    Ok(channel)
}

/// Execute a command asynchronously with PTY allocation.
///
/// Like `exec_command_async` but allocates a PTY before executing.
/// All output goes to the stdout buffer (no stderr separation in PTY mode).
///
/// Use this for commands that require a terminal (sudo, top, etc.).
pub async fn exec_pty_async(
    handle: Arc<client::Handle<SshClientHandler>>,
    command_text: String,
    timeout: Duration,
    command: Arc<RunningCommand>,
) {
    let Some(mut channel) = open_async_channel(&handle, &command).await else {
        return;
    };

    if request_pty(&channel, &command).await == Err(()) {
        return;
    }

    if exec_async_command(&channel, &command_text, &command).await == Err(()) {
        return;
    }

    run_cancel_timeout(&mut channel, &command_text, timeout, &command).await;
}

/// Request a PTY on an already-opened channel.
///
/// Returns `Err(())` and sets the error/status if the PTY request fails.
async fn request_pty(
    channel: &Channel<client::Msg>,
    command: &Arc<RunningCommand>,
) -> Result<(), ()> {
    if let Err(e) = channel.request_pty(true, "xterm", 80, 24, 0, 0, &[]).await {
        let _ = command.error.set(format!("Failed to request PTY: {e}"));
        broadcast_close(command, None);
        let _ = command.status_tx.send(AsyncCommandStatus::Failed);
        return Err(());
    }
    Ok(())
}

/// Flush threshold for batched output (8KB)
const FLUSH_THRESHOLD: usize = 8192;

/// Collect output from an SSH channel into the lock-free state.
///
/// The reader task owns the `OutputBuffer` exclusively (no shared mutex).
/// After each batch is flushed it publishes a fresh snapshot through
/// `output_history.store(...)` and broadcasts the delta as an `OutputChunk`.
///
/// Returns the terminal [`CollectStop`] reason. The staging buffers are
/// always flushed before returning so a cancel / timeout never drops
/// output the collector already received.
async fn collect_async_output(
    channel: &mut Channel<client::Msg>,
    command: &Arc<RunningCommand>,
    timeout: Duration,
) -> CollectStop {
    let max = usize::try_from(command_buffer_cap()).unwrap_or(usize::MAX);
    let mut buf = CollectBuffers {
        exit_code: None,
        owned: OutputBuffer::with_capacity(4096, 1024),
        stdout: Vec::with_capacity(4096),
        stderr: Vec::with_capacity(1024),
    };
    let stop = run_collect_loop(channel, command, timeout, &mut buf, max).await;
    flush_local_buffers(
        &mut buf.stdout,
        &mut buf.stderr,
        &mut buf.owned,
        command,
        max,
    );
    stop
}

/// Mutable staging state owned exclusively by the async output collector.
struct CollectBuffers {
    exit_code: Option<i32>,
    owned: OutputBuffer,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Read-loop for [`collect_async_output`]: races cancellation and the
/// timeout against inbound channel messages, breaking with the matching
/// [`CollectStop`]. Flushing is the caller's responsibility so it runs on
/// every exit path.
async fn run_collect_loop(
    channel: &mut Channel<client::Msg>,
    command: &Arc<RunningCommand>,
    timeout: Duration,
    buf: &mut CollectBuffers,
    max: usize,
) -> CollectStop {
    let sleep_to = time::sleep(timeout);
    tokio::pin!(sleep_to);
    loop {
        tokio::select! {
            biased;
            () = command.cancel_token.cancelled() => break CollectStop::Cancelled,
            () = &mut sleep_to => break CollectStop::TimedOut,
            msg = channel.wait() => {
                if process_channel_msg(
                    msg,
                    &mut buf.exit_code,
                    &mut buf.stdout,
                    &mut buf.stderr,
                    &mut buf.owned,
                    command,
                    max,
                ) {
                    break CollectStop::Completed(buf.exit_code);
                }
            }
        }
    }
}

/// Process a single channel message, returning true if the loop should break.
#[allow(
    clippy::too_many_arguments,
    reason = "channel message dispatch handles every shared piece of reader state"
)]
fn process_channel_msg(
    msg: Option<ChannelMsg>,
    exit_code: &mut Option<i32>,
    local_stdout: &mut Vec<u8>,
    local_stderr: &mut Vec<u8>,
    owned: &mut OutputBuffer,
    command: &Arc<RunningCommand>,
    max_buffer: usize,
) -> bool {
    match msg {
        Some(ChannelMsg::Data { data }) => {
            local_stdout.extend_from_slice(&data);
            if local_stdout.len() >= FLUSH_THRESHOLD {
                publish_stdout(owned, local_stdout, command, max_buffer);
            }
            false
        }
        Some(ChannelMsg::ExtendedData { data, ext: 1 }) => {
            local_stderr.extend_from_slice(&data);
            if local_stderr.len() >= FLUSH_THRESHOLD {
                publish_stderr(owned, local_stderr, command, max_buffer);
            }
            false
        }
        Some(ChannelMsg::ExitStatus { exit_status }) => {
            *exit_code = Some(exit_status.cast_signed());
            false
        }
        Some(ChannelMsg::Eof) => exit_code.is_some(),
        Some(ChannelMsg::Close) | None => true,
        Some(_) => false,
    }
}

/// Publish a stdout batch: broadcast the delta and store a fresh snapshot.
fn publish_stdout(
    owned: &mut OutputBuffer,
    local: &mut Vec<u8>,
    command: &Arc<RunningCommand>,
    max_buffer: usize,
) {
    let chunk = Bytes::from(mem::take(local));
    let dropped = owned.stdout.push(chunk.clone(), max_buffer);
    if dropped > 0 {
        let dropped_u64 = u64::try_from(dropped).unwrap_or(u64::MAX);
        let uri = format!("command://{}/output", command.info.command_id);
        SUBSCRIPTION_REGISTRY.compensate_truncation(&uri, dropped_u64);
    }
    command.output_history.store(Arc::new(owned.clone()));
    let seq = SUBSCRIPTION_REGISTRY.next_seq(ResourceKind::Command, &command.info.command_id);
    let tail = chunk.clone();
    let _ = command
        .output_tx
        .send(OutputChunk::Stdout { seq, data: chunk });
    SUBSCRIPTION_REGISTRY.poke(ResourceKind::Command, &command.info.command_id);
    // ADR 0006 Amendment 1 — feed the byte-threshold counter so a
    // chatty stdout flushes the push channel as soon as it has
    // produced `SSH_NOTIFY_FLUSH_BYTES` since the last broadcast.
    // ADR 0012 phase 9 — pass the raw tail so opt-in inline lanes
    // receive `notifications/ssh/output` synchronously from the
    // producer site, bypassing the debouncer.
    SUBSCRIPTION_REGISTRY.record_tail_bytes(
        ResourceKind::Command,
        &command.info.command_id,
        tail.as_ref(),
    );
}

/// Publish a stderr batch: broadcast the delta and store a fresh snapshot.
fn publish_stderr(
    owned: &mut OutputBuffer,
    local: &mut Vec<u8>,
    command: &Arc<RunningCommand>,
    max_buffer: usize,
) {
    let chunk = Bytes::from(mem::take(local));
    let dropped = owned.stderr.push(chunk.clone(), max_buffer);
    if dropped > 0 {
        let dropped_u64 = u64::try_from(dropped).unwrap_or(u64::MAX);
        let uri = format!("command://{}/output", command.info.command_id);
        SUBSCRIPTION_REGISTRY.compensate_truncation(&uri, dropped_u64);
    }
    command.output_history.store(Arc::new(owned.clone()));
    let seq = SUBSCRIPTION_REGISTRY.next_seq(ResourceKind::Command, &command.info.command_id);
    let tail = chunk.clone();
    let _ = command
        .output_tx
        .send(OutputChunk::Stderr { seq, data: chunk });
    SUBSCRIPTION_REGISTRY.poke(ResourceKind::Command, &command.info.command_id);
    // ADR 0006 Amendment 1 — mirror of the stdout path; chatty
    // stderr should flush the push channel just as fast.
    // ADR 0012 phase 9 — raw tail feeds inline-push lanes.
    SUBSCRIPTION_REGISTRY.record_tail_bytes(
        ResourceKind::Command,
        &command.info.command_id,
        tail.as_ref(),
    );
}

/// Flush remaining local buffers to the lock-free output state.
fn flush_local_buffers(
    local_stdout: &mut Vec<u8>,
    local_stderr: &mut Vec<u8>,
    owned: &mut OutputBuffer,
    command: &Arc<RunningCommand>,
    max_buffer: usize,
) {
    let had_stdout = !local_stdout.is_empty();
    let had_stderr = !local_stderr.is_empty();
    if had_stdout {
        publish_stdout(owned, local_stdout, command, max_buffer);
    }
    if had_stderr {
        publish_stderr(owned, local_stderr, command, max_buffer);
    }
}

/// Broadcast the terminal `Closed` frame. Errors are intentionally ignored:
/// no subscribers means there's nobody to notify.
///
/// Every terminal command path funnels through here (completion, failure,
/// cancellation and timeout), so the resource-end operation lands here too:
/// the pending window flushes, the lanes close and the per-resource state
/// is removed.
pub fn broadcast_close(command: &Arc<RunningCommand>, exit_code: Option<i32>) {
    let seq = SUBSCRIPTION_REGISTRY.next_seq(ResourceKind::Command, &command.info.command_id);
    let _ = command
        .output_tx
        .send(OutputChunk::Closed { seq, exit_code });
    SUBSCRIPTION_REGISTRY.poke(ResourceKind::Command, &command.info.command_id);
    SUBSCRIPTION_REGISTRY.end_resource(ResourceKind::Command, &command.info.command_id);
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "tests use unwrap for brevity per AGENTS.md test policy"
)]
mod tests {
    /// Terminal command paths: pending bytes are delivered once, then the
    /// lane, the peer and the per-resource state go.
    mod terminal {
        use crate::adapters::id_generator::uuid::UuidIds;
        use crate::adapters::ssh::internal::async_command_info::AsyncCommandInfo;
        use crate::adapters::ssh::internal::async_command_status::AsyncCommandStatus;
        use crate::adapters::ssh::internal::command_async::broadcast_close;
        use crate::adapters::ssh::internal::running_command::RunningCommand;
        use crate::adapters::subscription::GLOBAL_FORWARDER_TEST_LOCK;
        use crate::adapters::subscription::lane_bridge::LaneFanoutBridge;
        use crate::adapters::subscription::lane_bridge::install_lane_lifetime;
        use crate::adapters::subscription::legacy::ResourceKind;
        use crate::adapters::subscription::legacy::SUBSCRIPTION_REGISTRY;
        use crate::adapters::subscription::memory_registry::MemoryRegistry;
        use crate::adapters::subscription::subscriber_lane::SubscriberLaneAdapter;
        use crate::domain::error::DomainError;
        use crate::domain::filter_rule::FilterRule;
        use crate::domain::inline_payload::InlinePayload;
        use crate::domain::lag_policy::LagPolicy;
        use crate::domain::peer_id::PeerId;
        use crate::domain::subscription::SubId;
        use crate::domain::subscription_lifetime::SubscriptionLifetime;
        use crate::ports::lane_policy::LanePolicy;
        use crate::ports::local_subscriber_lane_async::SubscriberLaneAsync;
        use crate::ports::notifier::NotifierPort;
        use crate::ports::notifier::PeerHandle;
        use crate::ports::notifier::ProducerForwarder;
        use crate::ports::resource_kind::ResourceKind as PortKind;
        use std::sync::Arc;
        use std::sync::Mutex;
        use std::time::Duration;

        #[derive(Debug, Default)]
        pub(super) struct RecordingNotifier {
            pub(super) events: Mutex<Vec<String>>,
        }

        impl NotifierPort for RecordingNotifier {
            async fn notify_resource_updated(
                &self,
                _peer: Arc<dyn PeerHandle>,
                uri: &str,
            ) -> Result<(), DomainError> {
                self.events
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .push(uri.to_string());
                Ok(())
            }

            async fn notify_ssh_output(
                &self,
                _peer: Arc<dyn PeerHandle>,
                _payload: InlinePayload,
            ) -> Result<(), DomainError> {
                Ok(())
            }
        }

        #[derive(Debug)]
        pub(super) struct StubPeer {
            id: PeerId,
        }

        impl StubPeer {
            pub(super) fn new(id: &str) -> Arc<Self> {
                Arc::new(Self {
                    id: PeerId::new(id.to_string()),
                })
            }
        }

        impl PeerHandle for StubPeer {
            fn id(&self) -> PeerId {
                self.id.clone()
            }

            fn is_closed(&self) -> bool {
                false
            }
        }

        pub(super) struct Fixture {
            pub(super) registry: Arc<MemoryRegistry<RecordingNotifier>>,
            pub(super) lanes: Arc<SubscriberLaneAdapter<UuidIds>>,
            pub(super) notifier: Arc<RecordingNotifier>,
            _guard: tokio::sync::MutexGuard<'static, ()>,
        }

        pub(super) async fn install() -> Fixture {
            let guard = GLOBAL_FORWARDER_TEST_LOCK.lock().await;
            let notifier = Arc::new(RecordingNotifier::default());
            let registry = MemoryRegistry::new(Arc::clone(&notifier));
            let lanes = SubscriberLaneAdapter::new(Arc::new(UuidIds), 16, 16, 64);
            registry.install_lane_bridge(LaneFanoutBridge::with_inline_max(
                Arc::clone(&lanes),
                Arc::clone(&notifier),
                1024,
            ));
            install_lane_lifetime(&registry, &lanes, |_| {});
            SUBSCRIPTION_REGISTRY
                .install_forwarder(Arc::clone(&registry) as Arc<dyn ProducerForwarder>);
            Fixture {
                registry,
                lanes,
                notifier,
                _guard: guard,
            }
        }

        impl Fixture {
            pub(super) async fn open(&self, uri: &str, id: &str) -> SubId {
                self.lanes
                    .open_lane(
                        uri.to_string(),
                        PortKind::Command,
                        id.to_string(),
                        LanePolicy {
                            lag_policy: LagPolicy::Snapshot,
                            lifetime: SubscriptionLifetime::Manual,
                            filter: FilterRule::None,
                            buffer_size: 16,
                            peer: Some(StubPeer::new("peer-command") as Arc<dyn PeerHandle>),
                        },
                    )
                    .await
                    .expect("lane opens")
            }

            pub(super) async fn wait_gone(&self, sub_id: &SubId, id: &str, uri: &str) {
                let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
                while self.lanes.lane_by_id(sub_id).is_some()
                    || self.registry.subscribers_for_uri(uri) != 0
                {
                    assert!(
                        tokio::time::Instant::now() < deadline,
                        "terminal cleanup did not converge"
                    );
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                assert!(!self.registry.has_debouncer(PortKind::Command, id));
            }
        }

        fn running_command(id: &str) -> Arc<RunningCommand> {
            Arc::new(RunningCommand::new(AsyncCommandInfo {
                command_id: id.to_string(),
                session_id: "sess-terminal".to_string(),
                command: "true".to_string(),
                status: AsyncCommandStatus::Running,
                started_at: String::new(),
            }))
        }

        #[test]
        fn command_completion_delivers_the_pending_bytes_then_closes_the_lane_sync() {
            command_completion_delivers_the_pending_bytes_then_closes_the_lane();
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn command_completion_delivers_the_pending_bytes_then_closes_the_lane() {
            let fixture = install().await;
            let id = "cmd-terminal-complete";
            let uri = format!("command://{id}/output");
            let sub = fixture.open(&uri, id).await;
            SUBSCRIPTION_REGISTRY.record_tail_bytes(ResourceKind::Command, id, b"pending");
            broadcast_close(&running_command(id), Some(0));
            fixture.wait_gone(&sub, id, &uri).await;
            assert_eq!(
                fixture.notifier.events.lock().unwrap().len(),
                1,
                "exactly one final notification"
            );
        }

        #[test]
        fn command_cancel_delivers_the_pending_bytes_then_closes_the_lane_sync() {
            command_cancel_delivers_the_pending_bytes_then_closes_the_lane();
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn command_cancel_delivers_the_pending_bytes_then_closes_the_lane() {
            let fixture = install().await;
            let id = "cmd-terminal-cancel";
            let uri = format!("command://{id}/output");
            let sub = fixture.open(&uri, id).await;
            SUBSCRIPTION_REGISTRY.record_tail_bytes(ResourceKind::Command, id, b"pending");
            broadcast_close(&running_command(id), None);
            fixture.wait_gone(&sub, id, &uri).await;
            assert_eq!(fixture.notifier.events.lock().unwrap().len(), 1);
        }
    }
}
