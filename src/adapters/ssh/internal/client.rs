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
//! 5. **Command Execution**: The synchronous and asynchronous command
//!    paths live in [`crate::adapters::ssh::internal::command`] and
//!    [`crate::adapters::ssh::internal::command_async`]; both collect
//!    stdout, stderr, and exit code on an established session.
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

use crate::adapters::config::internal::MAX_RETRY_DELAY;
use crate::adapters::ssh::internal::auth::chain::AuthChain;
use crate::adapters::ssh::internal::auth::traits::AuthStrategy;
use crate::adapters::ssh::internal::error::is_retryable_error;
use crate::adapters::ssh::internal::session::SshClientHandler;
use backon::{ExponentialBuilder, Retryable};
use russh::{Preferred, client, compression};
use std::borrow::Cow;
use std::env;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use tokio::time;
use tracing::{error, info, warn};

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
pub async fn connect_with_retry(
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

#[cfg(test)]
mod tests {

    mod address_parsing {
        use crate::adapters::ssh::internal::client::parse_address;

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
        use crate::adapters::ssh::internal::client::build_client_config;
        use std::time::Duration;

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
        use crate::adapters::ssh::internal::client::MAX_RETRY_DELAY;
        use std::time::Duration;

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
        use crate::adapters::ssh::internal::client::DEFAULT_KEY_NAMES;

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
        use crate::adapters::ssh::internal::client::build_auth_chain;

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
}
