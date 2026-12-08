//! Parameters for the `shell` subcommand.

use std::path::PathBuf;
/// Parameters for the `shell` subcommand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellArgs {
    /// Remote host.
    pub host: String,
    /// Remote user.
    pub user: String,
    /// Optional path to the private key.
    pub key: Option<PathBuf>,
    /// Optional remote port.
    pub port: Option<u16>,
    /// PTY width.
    pub cols: u16,
    /// PTY height.
    pub rows: u16,
}
