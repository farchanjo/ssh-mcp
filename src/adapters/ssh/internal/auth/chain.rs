//! Authentication chain for trying multiple strategies.
//!
//! Each variant of [`Strategy`] wraps one concrete russh-handshake
//! strategy. Since AFIT (async `fn` in trait) is not dyn-safe, we
//! cannot store `Box<dyn AuthStrategy>` — the chain holds an enum and
//! dispatches statically through a single `match`. The trade-off is
//! one `match` per strategy attempt in exchange for dropping the
//! `async-trait` direct dependency from the crate.
//!
//! The agent strategy is the chain's only caller-bound implementation,
//! so [`AgentAuth`] and its identity loop live here rather than in a
//! module of their own.

use std::path::PathBuf;

use russh::{client, keys};
use tokio::io::{AsyncRead, AsyncWrite};
#[cfg(unix)]
use tokio::net::UnixStream;
use tracing::{debug, info};

use crate::adapters::ssh::internal::session::SshClientHandler;

use crate::adapters::ssh::internal::auth::key::KeyAuth;
use crate::adapters::ssh::internal::auth::password::PasswordAuth;
use crate::adapters::ssh::internal::auth::traits::AuthStrategy;

/// Statically dispatched russh-handshake strategy variant.
///
/// AFIT is not dyn-safe, so heterogeneous strategies cannot be stored
/// behind `Box<dyn AuthStrategy>`. This enum keeps the chain free of
/// dynamic dispatch (and therefore free of `async-trait`) while still
/// supporting every authentication method the v3 chain offered.
pub enum Strategy {
    /// Password handshake.
    Password(PasswordAuth),
    /// Private key file handshake.
    Key(KeyAuth),
    /// SSH agent handshake.
    Agent(AgentAuth),
}

impl Strategy {
    /// Forward the authentication call to the inner strategy.
    async fn authenticate(
        &self,
        handle: &mut client::Handle<SshClientHandler>,
        username: &str,
    ) -> Result<bool, String> {
        match self {
            Self::Password(inner) => inner.authenticate(handle, username).await,
            Self::Key(inner) => inner.authenticate(handle, username).await,
            Self::Agent(inner) => inner.authenticate(handle, username).await,
        }
    }

    /// Forward the strategy name (used for logging).
    const fn name(&self) -> &'static str {
        match self {
            Self::Password(_) => "password",
            Self::Key(_) => "key",
            Self::Agent(_) => "agent",
        }
    }
}

/// OpenSSH's well-known agent pipe on Windows.
#[cfg(windows)]
const OPENSSH_AGENT_PIPE: &str = r"\\.\pipe\openssh-ssh-agent";

/// Connect an [`AgentClient`] to the platform agent endpoint.
///
/// Unix: the socket named by `SSH_AUTH_SOCK`. Windows: the OpenSSH
/// For Windows agent named pipe (`\\.\pipe\openssh-ssh-agent`).
#[cfg(unix)]
async fn connect_agent() -> Result<keys::agent::client::AgentClient<UnixStream>, String> {
    keys::agent::client::AgentClient::connect_env()
        .await
        .map_err(|e| format!("Failed to connect to SSH agent: {e}"))
}

/// Windows counterpart of [`connect_agent`]: connects to the OpenSSH
/// agent named pipe. `SSH_AUTH_SOCK` has no meaning on Windows —
/// OpenSSH for Windows always uses the fixed pipe path.
#[cfg(windows)]
async fn connect_agent() -> Result<
    keys::agent::client::AgentClient<tokio::net::windows::named_pipe::NamedPipeClient>,
    String,
> {
    keys::agent::client::AgentClient::connect_named_pipe(OPENSSH_AGENT_PIPE)
        .await
        .map_err(|e| format!("Failed to connect to SSH agent named pipe: {e}"))
}

/// SSH agent authentication strategy.
///
/// Connects to the SSH agent (via `SSH_AUTH_SOCK`) and tries each
/// available identity until one succeeds.
pub struct AgentAuth;

impl AgentAuth {
    /// Create a new SSH agent authentication strategy.
    pub const fn new() -> Self {
        Self
    }
}

impl Default for AgentAuth {
    fn default() -> Self {
        Self::new()
    }
}

impl AuthStrategy for AgentAuth {
    async fn authenticate(
        &self,
        handle: &mut client::Handle<SshClientHandler>,
        username: &str,
    ) -> Result<bool, String> {
        let mut agent = connect_agent().await?;

        let identities = agent
            .request_identities()
            .await
            .map_err(|e| format!("Failed to get identities from SSH agent: {e}"))?;

        if identities.is_empty() {
            return Err("No identities found in SSH agent".to_string());
        }

        try_identities(handle, username, &identities, &mut agent).await
    }
}

/// Try each identity from the SSH agent until one succeeds.
///
/// Generic over the agent transport stream so the same loop drives the
/// Unix-domain socket (Unix) and the named pipe (Windows).
async fn try_identities<S>(
    handle: &mut client::Handle<SshClientHandler>,
    username: &str,
    identities: &[keys::agent::AgentIdentity],
    agent: &mut keys::agent::client::AgentClient<S>,
) -> Result<bool, String>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    for identity in identities {
        debug!("Trying SSH agent identity: {:?}", identity.comment());

        let hash_alg = handle
            .best_supported_rsa_hash()
            .await
            .ok()
            .flatten()
            .flatten();
        debug!("Using RSA hash algorithm: {:?}", hash_alg);

        let public_key = identity.public_key().into_owned();
        match handle
            .authenticate_publickey_with(username, public_key, hash_alg, agent)
            .await
        {
            Ok(result) if result.success() => {
                info!("Successfully authenticated with SSH agent");
                return Ok(true);
            }
            Ok(_) => {
                debug!("Agent identity not accepted, trying next...");
            }
            Err(e) => {
                debug!("Agent authentication error: {e}, trying next...");
            }
        }
    }

    Err("Agent authentication failed: no identities accepted".to_string())
}

/// Authentication chain that tries multiple strategies in order.
///
/// Strategies are tried in the order they were added. The first
/// successful authentication stops the chain and returns success.
///
/// # Example
///
/// ```ignore
/// let chain = AuthChain::new()
///     .with_password("secret")
///     .with_key("/path/to/key")
///     .with_agent();
///
/// let result = chain.authenticate(&mut handle, "username").await?;
/// ```
pub struct AuthChain {
    strategies: Vec<Strategy>,
}

impl AuthChain {
    /// Create a new empty authentication chain.
    pub const fn new() -> Self {
        Self {
            strategies: Vec::new(),
        }
    }

    /// Add password authentication to the chain.
    #[must_use]
    pub fn with_password(mut self, password: impl Into<String>) -> Self {
        self.strategies
            .push(Strategy::Password(PasswordAuth::new(password)));
        self
    }

    /// Add key-based authentication to the chain.
    #[must_use]
    pub fn with_key(mut self, key_path: impl Into<PathBuf>) -> Self {
        self.strategies.push(Strategy::Key(KeyAuth::new(key_path)));
        self
    }

    /// Add SSH agent authentication to the chain.
    #[must_use]
    pub fn with_agent(mut self) -> Self {
        self.strategies.push(Strategy::Agent(AgentAuth::new()));
        self
    }

    /// Check if the chain has any authentication strategies.
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.strategies.is_empty()
    }

    /// Get the number of strategies in the chain.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.strategies.len()
    }
}

impl Default for AuthChain {
    fn default() -> Self {
        Self::new()
    }
}

impl AuthChain {
    /// Run a single strategy from the chain, logging the outcome and
    /// returning `Some(Ok(true))` on success, `Some(Err(msg))` to short-
    /// circuit, or `None` to continue with the next strategy (recording
    /// the failure on `last_error`).
    async fn try_strategy(
        strategy: &Strategy,
        handle: &mut client::Handle<SshClientHandler>,
        username: &str,
        last_error: &mut Option<String>,
    ) -> Option<Result<bool, String>> {
        debug!("Trying authentication strategy: {}", strategy.name());
        match strategy.authenticate(handle, username).await {
            Ok(true) => {
                debug!(
                    "Authentication succeeded with strategy: {}",
                    strategy.name()
                );
                Some(Ok(true))
            }
            Ok(false) => {
                debug!("Authentication failed with strategy: {}", strategy.name());
                *last_error = Some(format!("{} authentication rejected", strategy.name()));
                None
            }
            Err(e) => {
                debug!(
                    "Authentication error with strategy {}: {}",
                    strategy.name(),
                    e
                );
                *last_error = Some(e);
                None
            }
        }
    }
}

impl AuthStrategy for AuthChain {
    async fn authenticate(
        &self,
        handle: &mut client::Handle<SshClientHandler>,
        username: &str,
    ) -> Result<bool, String> {
        if self.strategies.is_empty() {
            return Err("No authentication strategies configured".to_string());
        }
        let mut last_error = None;
        for strategy in &self.strategies {
            if let Some(result) =
                Self::try_strategy(strategy, handle, username, &mut last_error).await
            {
                return result;
            }
        }
        Err(last_error.unwrap_or_else(|| "All authentication methods failed".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::{AuthChain, PathBuf};

    #[test]
    fn empty_chain_has_zero_strategies() {
        let chain = AuthChain::new();
        assert!(chain.is_empty());
        assert_eq!(chain.len(), 0);
    }

    #[test]
    fn with_password_appends_strategy() {
        let chain = AuthChain::new().with_password("secret");
        assert!(!chain.is_empty());
        assert_eq!(chain.len(), 1);
    }

    #[test]
    fn with_key_appends_strategy() {
        let chain = AuthChain::new().with_key("/path/to/key");
        assert_eq!(chain.len(), 1);
    }

    #[test]
    fn with_agent_appends_strategy() {
        let chain = AuthChain::new().with_agent();
        assert_eq!(chain.len(), 1);
    }

    #[test]
    fn fluent_api_appends_in_order() {
        let chain = AuthChain::new()
            .with_password("secret")
            .with_key("/path/to/key")
            .with_agent();
        assert_eq!(chain.len(), 3);
    }

    #[test]
    fn default_constructs_empty_chain() {
        let chain = AuthChain::default();
        assert!(chain.is_empty());
    }

    #[test]
    fn fluent_api_preserves_order() {
        let chain = AuthChain::new()
            .with_password("pass1")
            .with_key("/key1")
            .with_password("pass2")
            .with_agent()
            .with_key("/key2");

        assert_eq!(chain.len(), 5);

        let names: Vec<_> = chain.strategies.iter().map(super::Strategy::name).collect();
        assert_eq!(names, vec!["password", "key", "password", "agent", "key"]);
    }

    #[test]
    fn supports_multiple_password_strategies() {
        let chain = AuthChain::new()
            .with_password("secret1")
            .with_password("secret2")
            .with_password("secret3");

        assert_eq!(chain.len(), 3);

        let names: Vec<_> = chain.strategies.iter().map(super::Strategy::name).collect();
        assert_eq!(names, vec!["password", "password", "password"]);
    }

    #[test]
    fn single_strategy_makes_chain_non_empty() {
        let chain = AuthChain::new().with_agent();
        assert!(!chain.is_empty());
        assert_eq!(chain.len(), 1);
    }

    #[test]
    fn accepts_owned_pathbuf_for_key() {
        let path = PathBuf::from("/custom/path/to/key");
        let chain = AuthChain::new().with_key(path);
        assert_eq!(chain.len(), 1);
    }

    #[test]
    fn accepts_owned_string_for_password() {
        let password = String::from("my_password");
        let chain = AuthChain::new().with_password(password);
        assert_eq!(chain.len(), 1);
    }

    #[test]
    fn supports_chaining_after_empty_check() {
        let chain = AuthChain::new();
        assert!(chain.is_empty());

        let chain = chain.with_password("secret");
        assert!(!chain.is_empty());
    }

    #[test]
    fn chain_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<AuthChain>();
    }

    #[test]
    fn empty_password_is_allowed() {
        let chain = AuthChain::new().with_password("");
        assert_eq!(chain.len(), 1);
    }

    #[test]
    fn empty_key_path_is_allowed() {
        let chain = AuthChain::new().with_key("");
        assert_eq!(chain.len(), 1);
    }

    #[test]
    fn supports_many_strategies() {
        let mut chain = AuthChain::new();
        for i in 0..100_u32 {
            chain = chain.with_password(format!("pass{i}"));
        }
        assert_eq!(chain.len(), 100);
    }

    #[test]
    fn mixed_types_preserve_count() {
        let chain = AuthChain::new()
            .with_password("p1")
            .with_key("/k1")
            .with_agent()
            .with_password("p2")
            .with_key("/k2")
            .with_agent();

        assert_eq!(chain.len(), 6);
    }

    #[test]
    fn supports_only_agent_strategies() {
        let chain = AuthChain::new().with_agent().with_agent().with_agent();

        assert_eq!(chain.len(), 3);
        let names: Vec<_> = chain.strategies.iter().map(super::Strategy::name).collect();
        assert!(names.iter().all(|n| *n == "agent"));
    }

    #[test]
    fn supports_only_key_strategies() {
        let chain = AuthChain::new()
            .with_key("/path/to/key1")
            .with_key("/path/to/key2")
            .with_key("/path/to/key3");

        assert_eq!(chain.len(), 3);
        let names: Vec<_> = chain.strategies.iter().map(super::Strategy::name).collect();
        assert!(names.iter().all(|n| *n == "key"));
    }

    #[test]
    fn rebuilding_chain_resets_state() {
        let chain = AuthChain::new().with_password("secret");
        assert!(!chain.is_empty());

        let chain = AuthChain::new();
        assert!(chain.is_empty());
    }

    #[test]
    fn default_is_empty_with_chain_name() {
        let chain = AuthChain::default();
        assert!(chain.is_empty());
        assert_eq!(chain.len(), 0);
    }

    #[test]
    fn explicit_strategies_keep_order() {
        let chain = AuthChain::new()
            .with_agent()
            .with_password("p")
            .with_key("/k");
        let names: Vec<_> = chain.strategies.iter().map(super::Strategy::name).collect();
        assert_eq!(names, vec!["agent", "password", "key"]);
    }

    #[test]
    fn len_grows_monotonically() {
        let mut chain = AuthChain::new();
        for i in 1..=10_usize {
            chain = chain.with_password(format!("p{i}"));
            assert_eq!(chain.len(), i);
        }
    }

    #[test]
    fn empty_chain_reports_is_empty() {
        let chain = AuthChain::new();
        assert!(chain.is_empty());
    }

    #[test]
    fn auth_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<super::AgentAuth>();
    }

    #[test]
    fn auth_is_const_constructible() {
        // `new` is `const fn` — the result can be assigned to a const.
        const _AGENT: super::AgentAuth = super::AgentAuth::new();
    }

    #[test]
    fn auth_unit_struct_size_is_zero() {
        // Unit-like struct: zero-sized.
        assert_eq!(std::mem::size_of::<super::AgentAuth>(), 0);
    }
}
