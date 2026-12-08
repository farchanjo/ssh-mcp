//! Synchronous SSH command execution.
//!
//! Opens a session channel, issues the exec request and collects the
//! output under a single deadline. Connection setup and authentication
//! live in [`crate::adapters::ssh::internal::client`]; the asynchronous
//! path lives in [`crate::adapters::ssh::internal::command_async`].

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use russh::{Channel, ChannelMsg, client};
use tokio::time;
use tracing::warn;

use crate::adapters::ssh::internal::command_async::is_transient_open_error;
use crate::adapters::ssh::internal::session::SshClientHandler;
use crate::adapters::ssh::internal::types::SshCommandResponse;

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

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "tests use unwrap for brevity per AGENTS.md test policy"
)]
mod tests {
    use super::*;

    #[test]
    fn deadline_covers_channel_open_and_exec() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .build()
            .expect("paused runtime");
        runtime.block_on(async {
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
        });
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
}
