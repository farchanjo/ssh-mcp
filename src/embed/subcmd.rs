//! One of the three documented subcommands.

use crate::embed::daemon_args::DaemonArgs;
use crate::embed::run_args::RunArgs;
use crate::embed::shell_args::ShellArgs;
/// One of the three documented subcommands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subcmd {
    /// Multi-session NDJSON command/event loop.
    Daemon(DaemonArgs),
    /// One-shot connect + exec + drain.
    Run(RunArgs),
    /// Interactive PTY shell.
    Shell(ShellArgs),
}
