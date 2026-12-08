//! Parameters for the `run` subcommand.

use std::path::PathBuf;
/// Parameters for the `run` subcommand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunArgs {
    /// Remote host (DNS or IP).
    pub host: String,
    /// Remote user.
    pub user: String,
    /// Optional path to the private key.
    pub key: Option<PathBuf>,
    /// Optional remote port.
    pub port: Option<u16>,
    /// Auto-disconnect after the command completes.
    pub auto_disconnect: bool,
    /// Trailing positional args = the remote command.
    pub command: Vec<String>,
}
