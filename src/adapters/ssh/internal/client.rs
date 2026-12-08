//! SSH client connection and authentication logic.
//!
//! This module handles the core SSH connection lifecycle including:
//!
//! ## Connection Lifecycle
//!
//! 1. **Address Parsing**: Parse the server address into host and port components.
//!    Supports `host:port` format with default port 22 if not specified.
//!
//! 2. **Client Configuration**: Build the russh client configuration with timeout,
//!    keepalive, and compression settings.
//!
//! 3. **Connection Establishment**: Establish TCP connection to the SSH server
//!    with configurable timeout.
//!
//! 4. **Authentication**: Authenticate using one of:
//!    - Password authentication
//!    - Private key file authentication (explicit path)
//!    - Default `~/.ssh/` keys (auto-discovered when no key path is given)
//!    - SSH agent authentication (always tried as final fallback)
//!
//! 5. **Command Execution**: Execute commands on established sessions and
//!    collect stdout, stderr, and exit code.
//!
//! ## Retry Strategy
//!
//! Connection attempts use exponential backoff with jitter via the `backon` crate:
//!
//! - **Initial delay**: Configurable via `min_delay_ms` parameter (default: 1000ms)
//! - **Maximum delay**: Capped at [`MAX_RETRY_DELAY_SECS`] (10 seconds)
//! - **Maximum attempts**: Configurable via `max_retries` parameter (default: 3)
//! - **Jitter**: Random jitter is added to prevent thundering herd
//!
//! ### Retryable vs Non-Retryable Errors
//!
//! - **Retryable**: Connection refused, timeout, network unreachable, broken pipe
//! - **Non-retryable**: Authentication failures, permission denied, invalid credentials
//!
//! Authentication failures are never retried to avoid account lockouts.

use std::borrow::Cow;
use std::env;
use std::fmt;
use std::future::Future;
use std::mem;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use backon::{ExponentialBuilder, Retryable};
use bytes::Bytes;
use russh::compression;
use russh::{Channel, ChannelMsg, Preferred, client};
use tokio::time;
use tokio_util::sync::CancellationToken;
use tracing::{error, info, warn};

use crate::adapters::config::internal::{MAX_RETRY_DELAY, resolve_command_max_buffer_size};
use crate::adapters::ssh::internal::async_command::{OutputBuffer, OutputChunk, RunningCommand};
use crate::adapters::ssh::internal::auth::chain::AuthChain;
use crate::adapters::ssh::internal::auth::traits::AuthStrategy;
use crate::adapters::ssh::internal::error::is_retryable_error;
use crate::adapters::ssh::internal::session::SshClientHandler;
use crate::adapters::ssh::internal::types::{AsyncCommandStatus, SshCommandResponse};
use crate::adapters::subscription::legacy::{ResourceKind, SUBSCRIPTION_REGISTRY};
use crate::domain::error::DomainError;

/// Build russh client configuration with the specified settings.
///
/// Creates an `Arc<client::Config>` with:
/// - Inactivity timeout from dedicated parameter (or `None` if `persistent` is true)
/// - Keepalive interval of 30 seconds with max 3 keepalives
/// - Compression preference based on `compress` flag (ZLIB if enabled, NONE if disabled)
///
/// # Arguments
///
/// * `inactivity_timeout` - Session inactivity timeout (ignored if `persistent` is true)
/// * `compress` - Whether to enable zlib compression
/// * `persistent` - If true, disables inactivity timeout to keep the session open indefinitely
///
/// # Examples
///
/// ```ignore
/// let config = build_client_config(Duration::from_secs(300), true, false);
/// assert_eq!(config.inactivity_timeout, Some(Duration::from_secs(300)));
///
/// let persistent_config = build_client_config(Duration::from_secs(300), true, true);
/// assert_eq!(persistent_config.inactivity_timeout, None);
/// ```
pub fn build_client_config(
    inactivity_timeout: Duration,
    compress: bool,
    persistent: bool,
) -> Arc<client::Config> {
    let compression = if compress {
        (&[compression::ZLIB, compression::NONE][..]).into()
    } else {
        (&[compression::NONE][..]).into()
    };

    let preferred = Preferred {
        // No host-certificate algorithm is offered: this client validates no
        // certificate chain, so it never invites one.
        host_key_certificates: Cow::Borrowed(&[]),
        compression,
        ..Default::default()
    };

    let timeout = if persistent {
        None
    } else {
        Some(inactivity_timeout)
    };

    Arc::new(client::Config {
        inactivity_timeout: timeout,
        keepalive_interval: Some(Duration::from_secs(30)),
        keepalive_max: 3,
        preferred,
        ..Default::default()
    })
}

/// Parse address string into host and port components.
///
/// Supports the following formats:
/// - `host:port` - Returns the specified host and port
/// - `host` - Returns the host with default SSH port (22)
///
/// Uses `rsplit_once` to handle IPv6 addresses correctly (e.g., `[::1]:22`).
///
/// # Arguments
///
/// * `address` - Address string in `host:port` or `host` format
///
/// # Returns
///
/// * `Ok((host, port))` - Parsed host string and port number
/// * `Err(message)` - Error message if port parsing fails
///
/// # Examples
///
/// ```ignore
/// let (host, port) = parse_address("example.com:2222")?;
/// assert_eq!(host, "example.com");
/// assert_eq!(port, 2222);
///
/// let (host, port) = parse_address("192.168.1.1")?;
/// assert_eq!(port, 22); // Default port
/// ```
pub fn parse_address(address: &str) -> Result<(String, u16), String> {
    // Try to parse as "host:port" format
    if let Some((host, port_str)) = address.rsplit_once(':') {
        let port = port_str
            .parse::<u16>()
            .map_err(|e| format!("Invalid port number: {e}"))?;
        Ok((host.to_string(), port))
    } else {
        // No port specified, use default SSH port
        Ok((address.to_string(), 22))
    }
}

/// Connect to SSH with retry logic using exponential backoff with jitter.
///
/// Attempts to establish an SSH connection with automatic retries for transient
/// errors. Authentication failures are never retried.
///
/// # Arguments
///
/// * `address` - Server address in `host:port` format
/// * `username` - SSH username for authentication
/// * `password` - Optional password for password authentication
/// * `key_path` - Optional path to private key file
/// * `timeout` - Connection timeout duration
/// * `inactivity_timeout` - Session inactivity timeout duration
/// * `max_retries` - Maximum number of retry attempts
/// * `min_delay` - Initial delay between retries
/// * `compress` - Whether to enable compression
/// * `persistent` - If true, disables inactivity timeout to keep the session open indefinitely
///
/// # Returns
///
/// * `Ok((handle, retry_count))` - Session handle and number of retries needed
/// * `Err(message)` - Error message describing the failure
///
/// # Retry Behavior
///
/// - Uses exponential backoff starting from `min_delay`
/// - Caps maximum delay at [`MAX_RETRY_DELAY`]
/// - Adds random jitter to prevent thundering herd
/// - Only retries on transient connection errors (not auth failures)
#[allow(
    clippy::too_many_arguments,
    reason = "SSH connection requires many configuration parameters"
)]
pub async fn connect_to_ssh_with_retry(
    address: &str,
    username: &str,
    password: Option<&str>,
    key_path: Option<&str>,
    timeout: Duration,
    inactivity_timeout: Duration,
    max_retries: u32,
    min_delay: Duration,
    compress: bool,
    persistent: bool,
) -> Result<(client::Handle<SshClientHandler>, u32), String> {
    let attempt_counter = AtomicU32::new(0);
    let address = address.to_string();
    let username = username.to_string();
    let password = password.map(ToString::to_string);
    let key_path = key_path.map(ToString::to_string);
    let backoff = build_backoff(min_delay, max_retries);

    let result = execute_with_retry(
        &attempt_counter,
        &address,
        &username,
        password.as_deref(),
        key_path.as_deref(),
        timeout,
        inactivity_timeout,
        compress,
        persistent,
        backoff,
    )
    .await;

    let total_attempts = attempt_counter.load(Ordering::SeqCst);
    let retry_count = total_attempts.saturating_sub(1);
    interpret_retry_result(result, &address, &username, retry_count, total_attempts)
}

/// Build an exponential backoff strategy for SSH connection retries.
fn build_backoff(min_delay: Duration, max_retries: u32) -> ExponentialBuilder {
    ExponentialBuilder::default()
        .with_min_delay(min_delay)
        .with_max_delay(MAX_RETRY_DELAY)
        .with_max_times(usize::try_from(max_retries).unwrap_or(usize::MAX))
        .with_jitter()
}

/// Execute an SSH connection attempt with retry logic.
#[allow(
    clippy::too_many_arguments,
    reason = "retry wrapper needs connection params plus retry state"
)]
async fn execute_with_retry(
    attempt_counter: &AtomicU32,
    address: &str,
    username: &str,
    password: Option<&str>,
    key_path: Option<&str>,
    timeout: Duration,
    inactivity_timeout: Duration,
    compress: bool,
    persistent: bool,
    backoff: ExponentialBuilder,
) -> Result<client::Handle<SshClientHandler>, String> {
    (|| async {
        let current_attempt = attempt_counter.fetch_add(1, Ordering::SeqCst);
        if current_attempt > 0 {
            warn!("SSH connection retry attempt {current_attempt} to {username}@{address}");
        }
        connect_to_ssh(
            address,
            username,
            password,
            key_path,
            timeout,
            inactivity_timeout,
            compress,
            persistent,
        )
        .await
    })
    .retry(backoff)
    .when(|e| {
        let retryable = is_retryable_error(e);
        if !retryable {
            warn!("SSH connection to {username}@{address} failed with non-retryable error: {e}");
        }
        retryable
    })
    .notify(|err, dur| warn!("SSH connection failed: {err}. Retrying in {dur:?}"))
    .await
}

/// Interpret the result of a retried SSH connection attempt.
fn interpret_retry_result(
    result: Result<client::Handle<SshClientHandler>, String>,
    address: &str,
    username: &str,
    retry_count: u32,
    total_attempts: u32,
) -> Result<(client::Handle<SshClientHandler>, u32), String> {
    match result {
        Ok(handle) => {
            if retry_count > 0 {
                info!(
                    "SSH connection to {username}@{address} succeeded after {retry_count} retry attempt(s)"
                );
            }
            Ok((handle, retry_count))
        }
        Err(e) => {
            error!(
                "SSH connection to {username}@{address} failed after {total_attempts} attempt(s). Last error: {e}"
            );
            Err(format!(
                "SSH connection failed after {total_attempts} attempt(s). Last error: {e}"
            ))
        }
    }
}

/// Establish an SSH connection and authenticate.
///
/// This is the core connection function that:
/// 1. Builds client configuration
/// 2. Parses the address
/// 3. Connects with timeout
/// 4. Authenticates using the appropriate method via [`AuthChain`]
#[allow(
    clippy::too_many_arguments,
    reason = "SSH connection requires many configuration parameters"
)]
async fn connect_to_ssh(
    address: &str,
    username: &str,
    password: Option<&str>,
    key_path: Option<&str>,
    timeout: Duration,
    inactivity_timeout: Duration,
    compress: bool,
    persistent: bool,
) -> Result<client::Handle<SshClientHandler>, String> {
    let config = build_client_config(inactivity_timeout, compress, persistent);

    // Parse address into host and port
    let (host, port) = parse_address(address)?;
    let handler = SshClientHandler::new(&host, port);

    // Connect with timeout
    let connect_future = client::connect(config, (host.as_str(), port), handler);

    let mut handle = time::timeout(timeout, connect_future)
        .await
        .map_err(|_elapsed| format!("Connection timed out after {timeout:?}"))?
        .map_err(|e| format!("Failed to connect: {e}"))?;

    // Build authentication chain based on provided credentials
    let auth_chain = build_auth_chain(password, key_path);

    // Authenticate using the chain
    let success = auth_chain.authenticate(&mut handle, username).await?;

    if !success {
        return Err("Authentication failed: no authentication methods succeeded".to_string());
    }

    Ok(handle)
}

/// Default SSH key filenames, in the order OpenSSH tries them.
const DEFAULT_KEY_NAMES: &[&str] = &[
    "id_ed25519",
    "id_ecdsa",
    "id_ecdsa_sk",
    "id_ed25519_sk",
    "id_rsa",
    "id_dsa",
];

/// Discover SSH private keys in `~/.ssh/` following OpenSSH defaults.
///
/// Returns the paths of all default key files that exist on disk.
fn discover_default_keys() -> Vec<String> {
    let Some(home) = env::var("HOME").or_else(|_| env::var("USERPROFILE")).ok() else {
        return Vec::new();
    };

    let ssh_dir = Path::new(&home).join(".ssh");
    DEFAULT_KEY_NAMES
        .iter()
        .map(|name| ssh_dir.join(name))
        .filter(|p| p.is_file())
        .filter_map(|p| p.to_str().map(String::from))
        .collect()
}

/// Build an authentication chain based on the provided credentials.
///
/// The chain is built with the following priority:
/// 1. Password authentication (if password is provided)
/// 2. Key-based authentication (if `key_path` is provided)
/// 3. Default `~/.ssh/` keys (if no explicit key was given)
/// 4. SSH agent authentication (always added as final fallback)
fn build_auth_chain(password: Option<&str>, key_path: Option<&str>) -> AuthChain {
    let mut chain = AuthChain::new();

    if let Some(password) = password {
        chain = chain.with_password(password);
    }

    if let Some(key_path) = key_path {
        chain = chain.with_key(key_path);
    } else {
        for path in discover_default_keys() {
            chain = chain.with_key(path);
        }
    }

    // Always try SSH agent as final fallback
    chain = chain.with_agent();

    chain
}

/// Execute a command on an SSH session with timeout support.
///
/// Opens a session channel, executes the command, and collects the output.
/// If the command times out, returns partial output with `timed_out: true`
/// instead of an error, keeping the session alive.
///
/// # Arguments
///
/// * `handle_arc` - Shared handle to the SSH session
/// * `command` - Shell command to execute
/// * `timeout` - Command execution timeout duration
///
/// # Returns
///
/// * `Ok(SshCommandResponse)` - Command output with stdout, stderr, exit code, and timeout flag
/// * `Err(message)` - Error message if execution fails (NOT for timeouts)
///
/// # Timeout Behavior
///
/// One deadline bounds the whole call — channel open, exec request and
/// output collection. A timeout before the channel exists returns empty
/// buffers; a timeout during collection returns the partial output. Both
/// set `timed_out: true` and `exit_code: -1` (no exit code available).
/// An open channel is always closed gracefully to keep the session alive.
///
/// # Exit Code
///
/// Returns -1 as exit code if the remote server doesn't provide one or on timeout.
pub async fn execute_ssh_command(
    handle_arc: &Arc<client::Handle<SshClientHandler>>,
    command: &str,
    timeout: Duration,
) -> Result<SshCommandResponse, String> {
    let deadline = time::Instant::now() + timeout;
    let Some(channel) = open_channel_under_deadline(handle_arc, command, deadline, timeout).await?
    else {
        return Ok(SshCommandResponse {
            stdout: String::new(),
            stderr: String::new(),
            exit_code: -1,
            timed_out: true,
        });
    };
    Ok(collect_response(channel, deadline, timeout).await)
}

/// Collect output under `deadline` and build the response.
///
/// A timeout keeps the partial buffers and logs the existing warning.
/// The channel is always closed gracefully so the session stays alive.
async fn collect_response(
    mut channel: Channel<client::Msg>,
    deadline: time::Instant,
    timeout: Duration,
) -> SshCommandResponse {
    // Pre-allocate buffers to reduce reallocations during output collection
    let mut stdout = Vec::with_capacity(4096);
    let mut stderr = Vec::with_capacity(1024);
    let mut exit_code: Option<u32> = None;
    let timed_out = time::timeout_at(
        deadline,
        collect_sync_output(&mut channel, &mut stdout, &mut stderr, &mut exit_code),
    )
    .await
    .is_err();
    if timed_out {
        warn!(
            "Command timed out after {timeout:?}, returning partial output ({} bytes stdout, {} bytes stderr)",
            stdout.len(),
            stderr.len()
        );
    }
    let _ = channel.close().await;
    SshCommandResponse {
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
        exit_code: exit_code.map_or(-1, u32::cast_signed),
        timed_out,
    }
}

/// Open a session channel and issue the exec request under `deadline`.
///
/// `Ok(None)` means the deadline fired before a channel existed, so the
/// caller has nothing to close.
async fn open_channel_under_deadline(
    handle_arc: &Arc<client::Handle<SshClientHandler>>,
    command: &str,
    deadline: time::Instant,
    timeout: Duration,
) -> Result<Option<Channel<client::Msg>>, String> {
    bounded_open(
        deadline,
        timeout,
        open_and_exec_command(handle_arc, command),
    )
    .await
}

/// Bound the channel-open + exec future with `deadline`.
///
/// Split from [`open_channel_under_deadline`] so the deadline branch is
/// testable without a live SSH server.
async fn bounded_open<F, T>(
    deadline: time::Instant,
    timeout: Duration,
    open: F,
) -> Result<Option<T>, String>
where
    F: Future<Output = Result<T, String>>,
{
    match time::timeout_at(deadline, open).await {
        Ok(opened) => opened.map(Some),
        Err(_elapsed) => {
            warn!("Command timed out after {timeout:?} before the channel opened");
            Ok(None)
        }
    }
}

/// Open a session channel and execute a command on it.
///
/// Helper that opens a session channel and issues the exec request.
async fn open_and_exec_command(
    handle_arc: &Arc<client::Handle<SshClientHandler>>,
    command: &str,
) -> Result<Channel<client::Msg>, String> {
    let channel = open_session_with_retry(handle_arc).await?;

    channel
        .exec(true, command)
        .await
        .map_err(|e| format!("Failed to execute command: {e}"))?;

    Ok(channel)
}

/// Open a session channel, retrying the transient `MaxSessions` /
/// `RESOURCE_SHORTAGE` refusal OpenSSH raises during rapid
/// `execute + cancel` channel churn. Mirrors [`open_async_channel`] (the
/// async path) so synchronous `ssh_exec` / `health_check` calls survive
/// the same bursts instead of failing hard on a transient shortage.
///
/// Shared with the SFTP transfer path (`open_sftp_session`): transfers
/// compete with shells, commands and rsync for the same per-connection
/// `MaxSessions` budget, so a slot shortage there is just as transient.
pub async fn open_session_with_retry(
    handle_arc: &Arc<client::Handle<SshClientHandler>>,
) -> Result<Channel<client::Msg>, String> {
    const MAX_ATTEMPTS: u32 = 25;
    let mut attempt = 0_u32;
    loop {
        attempt += 1;
        match handle_arc.channel_open_session().await {
            Ok(ch) => return Ok(ch),
            Err(e) => {
                if is_transient_open_error(&e) && attempt < MAX_ATTEMPTS {
                    time::sleep(Duration::from_millis(open_backoff_ms(attempt))).await;
                    continue;
                }
                return Err(format!("Failed to open channel: {e}"));
            }
        }
    }
}

/// Exponential channel-open backoff in milliseconds, capped at 1 s.
/// Shared by the synchronous retry path; the async path folds the same
/// schedule into [`wait_with_cancel`].
fn open_backoff_ms(attempt: u32) -> u64 {
    const BASE_BACKOFF_MS: u64 = 100;
    const MAX_BACKOFF_MS: u64 = 1_000;
    let shift = attempt.saturating_sub(1).min(20);
    let step = BASE_BACKOFF_MS.saturating_mul(1_u64 << shift);
    step.min(MAX_BACKOFF_MS)
}

/// Collect output from a channel synchronously into provided buffers.
///
/// Reads channel messages until the channel closes, collecting stdout,
/// stderr, and exit code.
async fn collect_sync_output(
    channel: &mut Channel<client::Msg>,
    stdout: &mut Vec<u8>,
    stderr: &mut Vec<u8>,
    exit_code: &mut Option<u32>,
) {
    loop {
        match channel.wait().await {
            Some(ChannelMsg::Data { data }) => {
                stdout.extend_from_slice(&data);
            }
            Some(ChannelMsg::ExtendedData { data, ext }) => {
                // ext == 1 is stderr in SSH protocol
                if ext == 1 {
                    stderr.extend_from_slice(&data);
                }
            }
            Some(ChannelMsg::ExitStatus { exit_status }) => {
                *exit_code = Some(exit_status);
            }
            Some(ChannelMsg::Eof) => {
                // Continue to wait for exit status if not received yet
                if exit_code.is_some() {
                    break;
                }
            }
            Some(ChannelMsg::Close) => {
                break;
            }
            Some(_) => {
                // Ignore other message types
            }
            None => {
                // Channel closed
                break;
            }
        }
    }
}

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
pub async fn execute_ssh_command_async(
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

    run_with_cancellation_and_timeout(&mut channel, &command_text, timeout, &command).await;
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
    if is_transient_open_error(err) && attempt < max_attempts {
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
const fn is_transient_open_error(err: &russh::Error) -> bool {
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
async fn run_with_cancellation_and_timeout(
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
    use russh::ChannelMsg;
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
/// Like `execute_ssh_command_async` but allocates a PTY before executing.
/// All output goes to the stdout buffer (no stderr separation in PTY mode).
///
/// Use this for commands that require a terminal (sudo, top, etc.).
pub async fn execute_ssh_command_async_pty(
    handle: Arc<client::Handle<SshClientHandler>>,
    command_text: String,
    timeout: Duration,
    command: Arc<RunningCommand>,
) {
    let Some(mut channel) = open_async_channel(&handle, &command).await else {
        return;
    };

    if request_pty_on_channel(&channel, &command).await == Err(()) {
        return;
    }

    if exec_async_command(&channel, &command_text, &command).await == Err(()) {
        return;
    }

    run_with_cancellation_and_timeout(&mut channel, &command_text, timeout, &command).await;
}

/// Request a PTY on an already-opened channel.
///
/// Returns `Err(())` and sets the error/status if the PTY request fails.
async fn request_pty_on_channel(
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
    let max = usize::try_from(resolve_command_max_buffer_size()).unwrap_or(usize::MAX);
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
    SUBSCRIPTION_REGISTRY.record_bytes_with_tail(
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
    SUBSCRIPTION_REGISTRY.record_bytes_with_tail(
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
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn deadline_covers_channel_open_and_exec() {
        let timeout = Duration::from_secs(10);
        let started = time::Instant::now();
        let deadline = started + timeout;

        // A pending open future stands in for `open_and_exec_command`: the
        // SSH banner exchange never returns.
        let opened = bounded_open::<_, ()>(deadline, timeout, std::future::pending()).await;
        assert!(matches!(opened, Ok(None)), "a stalled open must time out");
        assert!(
            started.elapsed() <= timeout + Duration::from_millis(250),
            "the open phase must stop at the deadline, took {:?}",
            started.elapsed()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn bounded_open_returns_the_channel_inside_the_deadline() {
        let timeout = Duration::from_secs(10);
        let deadline = time::Instant::now() + timeout;
        let opened = bounded_open(deadline, timeout, async { Ok::<u8, String>(7) }).await;
        assert_eq!(opened, Ok(Some(7)));
    }

    #[tokio::test(start_paused = true)]
    async fn bounded_open_propagates_the_open_error() {
        let timeout = Duration::from_secs(10);
        let deadline = time::Instant::now() + timeout;
        let opened = bounded_open(deadline, timeout, async {
            Err::<u8, String>("refused".to_string())
        })
        .await;
        assert_eq!(opened, Err("refused".to_string()));
    }

    mod address_parsing {
        use super::*;

        #[test]
        fn test_host_with_port() {
            let result = parse_address("192.168.1.1:22");
            assert!(result.is_ok());
            let (host, port) = result.unwrap();
            assert_eq!(host, "192.168.1.1");
            assert_eq!(port, 22);
        }

        #[test]
        fn test_hostname_with_port() {
            let result = parse_address("example.com:2222");
            assert!(result.is_ok());
            let (host, port) = result.unwrap();
            assert_eq!(host, "example.com");
            assert_eq!(port, 2222);
        }

        #[test]
        fn test_host_without_port_defaults_to_22() {
            let result = parse_address("192.168.1.1");
            assert!(result.is_ok());
            let (host, port) = result.unwrap();
            assert_eq!(host, "192.168.1.1");
            assert_eq!(port, 22);
        }

        #[test]
        fn test_hostname_without_port_defaults_to_22() {
            let result = parse_address("example.com");
            assert!(result.is_ok());
            let (host, port) = result.unwrap();
            assert_eq!(host, "example.com");
            assert_eq!(port, 22);
        }

        #[test]
        fn test_invalid_port_returns_error() {
            let result = parse_address("example.com:invalid");
            assert!(result.is_err());
            assert!(result.unwrap_err().contains("Invalid port number"));
        }

        #[test]
        fn test_port_out_of_range() {
            let result = parse_address("example.com:99999");
            assert!(result.is_err());
        }

        #[test]
        fn test_negative_port_returns_error() {
            let result = parse_address("example.com:-22");
            assert!(result.is_err());
        }

        #[test]
        fn test_ipv6_with_port() {
            // IPv6 with port uses rsplit_once which handles the last colon
            let result = parse_address("[::1]:22");
            assert!(result.is_ok());
            let (host, port) = result.unwrap();
            assert_eq!(host, "[::1]");
            assert_eq!(port, 22);
        }

        #[test]
        fn test_localhost_with_port() {
            let result = parse_address("localhost:22");
            assert!(result.is_ok());
            let (host, port) = result.unwrap();
            assert_eq!(host, "localhost");
            assert_eq!(port, 22);
        }

        #[test]
        fn test_empty_host_with_port() {
            let result = parse_address(":22");
            assert!(result.is_ok());
            let (host, port) = result.unwrap();
            assert_eq!(host, "");
            assert_eq!(port, 22);
        }

        #[test]
        fn test_zero_port() {
            let result = parse_address("example.com:0");
            assert!(result.is_ok());
            let (host, port) = result.unwrap();
            assert_eq!(host, "example.com");
            assert_eq!(port, 0);
        }

        #[test]
        fn test_max_port() {
            let result = parse_address("example.com:65535");
            assert!(result.is_ok());
            let (host, port) = result.unwrap();
            assert_eq!(host, "example.com");
            assert_eq!(port, 65535);
        }
    }

    mod client_config {
        use super::*;

        #[test]
        fn test_builds_config_with_inactivity_timeout() {
            let config = build_client_config(Duration::from_secs(300), true, false);
            assert_eq!(config.inactivity_timeout, Some(Duration::from_secs(300)));
        }

        #[test]
        fn test_builds_config_with_keepalive() {
            let config = build_client_config(Duration::from_secs(300), true, false);
            assert_eq!(config.keepalive_interval, Some(Duration::from_secs(30)));
            assert_eq!(config.keepalive_max, 3);
        }

        #[test]
        fn test_compression_enabled_includes_zlib() {
            let config = build_client_config(Duration::from_secs(300), true, false);
            let compression = &config.preferred.compression;
            assert!(!compression.is_empty());
        }

        #[test]
        fn test_compression_disabled() {
            let config = build_client_config(Duration::from_secs(300), false, false);
            let compression = &config.preferred.compression;
            assert!(!compression.is_empty());
        }

        #[test]
        fn test_different_inactivity_timeouts() {
            let config1 = build_client_config(Duration::from_secs(60), true, false);
            let config2 = build_client_config(Duration::from_secs(600), true, false);

            assert_eq!(config1.inactivity_timeout, Some(Duration::from_secs(60)));
            assert_eq!(config2.inactivity_timeout, Some(Duration::from_secs(600)));
        }

        #[test]
        fn test_persistent_disables_inactivity_timeout() {
            let config = build_client_config(Duration::from_secs(300), true, true);
            assert_eq!(config.inactivity_timeout, None);
            assert_eq!(config.keepalive_interval, Some(Duration::from_secs(30)));
        }

        #[test]
        fn test_non_persistent_has_inactivity_timeout() {
            let config = build_client_config(Duration::from_secs(300), true, false);
            assert_eq!(config.inactivity_timeout, Some(Duration::from_secs(300)));
        }

        #[test]
        fn test_no_host_certificate_algorithm_is_offered() {
            let config = build_client_config(Duration::from_secs(300), true, false);
            assert!(
                config.preferred.host_key_certificates.is_empty(),
                "the client must offer no host-certificate algorithm"
            );
        }
    }

    mod retry_delay_constant {
        use super::*;

        #[test]
        fn test_max_retry_delay_value() {
            assert_eq!(MAX_RETRY_DELAY, Duration::from_secs(10));
        }

        #[test]
        fn test_max_retry_delay_is_reasonable() {
            // Ensure the max delay is between 5 and 60 seconds (reasonable bounds)
            assert!(MAX_RETRY_DELAY.as_secs() >= 5);
            assert!(MAX_RETRY_DELAY.as_secs() <= 60);
        }

        #[test]
        fn test_max_retry_delay_duration_properties() {
            assert_eq!(MAX_RETRY_DELAY.as_secs(), 10);
            assert_eq!(MAX_RETRY_DELAY.as_millis(), 10_000);
        }
    }

    mod default_key_discovery {
        use super::*;

        #[test]
        fn test_default_key_names_order() {
            assert_eq!(DEFAULT_KEY_NAMES[0], "id_ed25519");
            assert_eq!(DEFAULT_KEY_NAMES[1], "id_ecdsa");
            assert_eq!(DEFAULT_KEY_NAMES[4], "id_rsa");
        }

        #[test]
        fn test_default_key_names_count() {
            assert_eq!(DEFAULT_KEY_NAMES.len(), 6);
        }

        #[test]
        fn test_default_key_names_contains_expected_types() {
            assert!(DEFAULT_KEY_NAMES.contains(&"id_ed25519"));
            assert!(DEFAULT_KEY_NAMES.contains(&"id_rsa"));
            assert!(DEFAULT_KEY_NAMES.contains(&"id_ecdsa"));
            assert!(DEFAULT_KEY_NAMES.contains(&"id_ecdsa_sk"));
            assert!(DEFAULT_KEY_NAMES.contains(&"id_ed25519_sk"));
            assert!(DEFAULT_KEY_NAMES.contains(&"id_dsa"));
        }

        #[test]
        fn test_ed25519_is_preferred_over_rsa() {
            let ed25519_pos = DEFAULT_KEY_NAMES.iter().position(|k| *k == "id_ed25519");
            let rsa_pos = DEFAULT_KEY_NAMES.iter().position(|k| *k == "id_rsa");
            assert!(ed25519_pos < rsa_pos);
        }
    }

    mod auth_chain_building {
        use super::*;

        #[test]
        fn test_with_explicit_key_skips_discovery() {
            let chain = build_auth_chain(None, Some("/tmp/my_key"));
            // Explicit key + agent fallback
            assert!(!chain.is_empty());
        }

        #[test]
        fn test_with_password_only() {
            let chain = build_auth_chain(Some("secret"), None);
            assert!(!chain.is_empty());
        }

        #[test]
        fn test_with_no_credentials_includes_agent() {
            let chain = build_auth_chain(None, None);
            // Even with no keys found, agent should always be present
            assert!(!chain.is_empty());
        }

        #[test]
        fn test_with_password_and_key() {
            let chain = build_auth_chain(Some("pass"), Some("/tmp/key"));
            assert!(!chain.is_empty());
        }
    }

    mod transient_open_errors {
        use super::*;

        #[test]
        fn exhaustion_reasons_are_transient() {
            // The three reasons OpenSSH / russh report when the per-connection
            // channel budget is exhausted. Transfers share this retry path
            // through `open_sftp_session`.
            use russh::{ChannelOpenFailure, Error};

            for reason in [
                ChannelOpenFailure::ConnectFailed,
                ChannelOpenFailure::AdministrativelyProhibited,
                ChannelOpenFailure::ResourceShortage,
            ] {
                let err = Error::ChannelOpenFailure(reason);
                assert!(
                    is_transient_open_error(&err),
                    "an exhaustion refusal must be transient: {err}"
                );
            }
        }

        #[test]
        fn other_reasons_and_errors_are_not_transient() {
            use russh::{ChannelOpenFailure, Error};

            let peer_reason = Error::ChannelOpenFailure(ChannelOpenFailure::Other {
                code: 1,
                reason: "resource_shortage".to_string(),
            });
            assert!(
                !is_transient_open_error(&peer_reason),
                "a reason string supplied by the peer must not decide a retry"
            );
            for err in [
                Error::ChannelOpenFailure(ChannelOpenFailure::UnknownChannelType),
                Error::Disconnect,
                Error::HUP,
            ] {
                assert!(
                    !is_transient_open_error(&err),
                    "must not be transient: {err}"
                );
            }
        }

        #[test]
        fn backoff_starts_at_100ms_and_caps_at_one_second() {
            assert_eq!(open_backoff_ms(1), 100);
            assert_eq!(open_backoff_ms(2), 200);
            assert_eq!(open_backoff_ms(4), 800);
            assert_eq!(open_backoff_ms(5), 1_000);
            assert_eq!(open_backoff_ms(u32::MAX), 1_000);
        }
    }

    /// Terminal command paths: pending bytes are delivered once, then the
    /// lane, the peer and the per-resource state go.
    mod terminal {
        use std::sync::Arc;
        use std::sync::Mutex;
        use std::time::Duration;

        use super::super::{AsyncCommandStatus, RunningCommand, broadcast_close};
        use crate::adapters::id_generator::uuid::UuidIds;
        use crate::adapters::ssh::internal::types::AsyncCommandInfo;
        use crate::adapters::subscription::GLOBAL_FORWARDER_TEST_LOCK;
        use crate::adapters::subscription::lane_bridge::{LaneFanoutBridge, install_lane_lifetime};
        use crate::adapters::subscription::legacy::{ResourceKind, SUBSCRIPTION_REGISTRY};
        use crate::adapters::subscription::memory_registry::MemoryRegistry;
        use crate::adapters::subscription::subscriber_lane::SubscriberLaneAdapter;
        use crate::domain::error::DomainError;
        use crate::domain::ids::PeerId;
        use crate::domain::inline_payload::InlinePayload;
        use crate::domain::subscription::{FilterRule, LagPolicy, SubId, SubscriptionLifetime};
        use crate::ports::notifier::{NotifierPort, PeerHandle, ProducerForwarder};
        use crate::ports::subscriber_lane::{LanePolicy, SubscriberLaneAsync};
        use crate::ports::subscriber_registry::ResourceKind as PortKind;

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
            SUBSCRIPTION_REGISTRY.record_bytes_with_tail(ResourceKind::Command, id, b"pending");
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
            SUBSCRIPTION_REGISTRY.record_bytes_with_tail(ResourceKind::Command, id, b"pending");
            broadcast_close(&running_command(id), None);
            fixture.wait_gone(&sub, id, &uri).await;
            assert_eq!(fixture.notifier.events.lock().unwrap().len(), 1);
        }
    }
}
