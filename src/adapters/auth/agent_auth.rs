//! SSH agent authentication strategy adapter.
use russh::keys;
use std::path::Path;
#[cfg(unix)]
use tokio::net::UnixStream;
#[cfg(windows)]
use tokio::net::windows::named_pipe::NamedPipeClient;

use crate::domain::agent_socket_path::AgentSocketPath;
use crate::domain::auth::AuthOutcome;
use crate::domain::auth_error::AuthError;
use crate::domain::credentials::Credentials;
use crate::ports::auth_strategy::AuthStrategyPort;
/// SSH agent authentication strategy adapter.
///
/// Stateless, zero-sized. The agent socket path travels inside the
/// [`Credentials::Agent`] payload (`None` => fall back to `SSH_AUTH_SOCK`).
#[derive(Debug, Default, Clone, Copy)]
pub struct AgentAuth;

impl AuthStrategyPort for AgentAuth {
    fn name(&self) -> &'static str {
        "agent"
    }

    async fn authenticate(&self, credentials: &Credentials) -> Result<AuthOutcome, AuthError> {
        let Credentials::Agent { socket, .. } = credentials else {
            return Ok(AuthOutcome::Rejected);
        };

        let mut client = open_agent_client(socket.as_ref().map(AgentSocketPath::as_path)).await?;

        let identities = client
            .request_identities()
            .await
            .map_err(|err| AuthError::AgentUnavailable(err.to_string()))?;

        if identities.is_empty() {
            Ok(AuthOutcome::Rejected)
        } else {
            Ok(AuthOutcome::Authenticated)
        }
    }
}

/// Open the platform agent transport for the given socket/pipe path.
///
/// Unix: `socket` (or `SSH_AUTH_SOCK` when `None`) names a Unix-domain
/// socket. Windows: OpenSSH for Windows always serves the fixed named
/// pipe `\\.\pipe\openssh-ssh-agent` — `socket`, when present, overrides
/// it with a custom pipe path.
#[cfg(unix)]
async fn open_agent_client(
    socket: Option<&Path>,
) -> Result<keys::agent::client::AgentClient<UnixStream>, AuthError> {
    let fail = |err: keys::Error| AuthError::AgentUnavailable(err.to_string());
    match socket {
        Some(path) => keys::agent::client::AgentClient::connect_uds(path)
            .await
            .map_err(fail),
        None => keys::agent::client::AgentClient::connect_env()
            .await
            .map_err(fail),
    }
}

/// Windows counterpart of [`open_agent_client`].
#[cfg(windows)]
async fn open_agent_client(
    socket: Option<&Path>,
) -> Result<keys::agent::client::AgentClient<NamedPipeClient>, AuthError> {
    let fail = |err: keys::Error| AuthError::AgentUnavailable(err.to_string());
    let default_pipe = Path::new(r"\\.\pipe\openssh-ssh-agent");
    keys::agent::client::AgentClient::connect_named_pipe(socket.unwrap_or(default_pipe))
        .await
        .map_err(fail)
}

/// Unsupported-platform stub of [`open_agent_client`].
#[cfg(not(any(unix, windows)))]
async fn open_agent_client(
    _socket: Option<&Path>,
) -> Result<keys::agent::client::AgentClient<std::io::Cursor<Vec<u8>>>, AuthError> {
    Err(AuthError::AgentUnavailable(
        "SSH agent transport unsupported on this platform".to_string(),
    ))
}
