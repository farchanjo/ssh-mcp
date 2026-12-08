//! Errors surfaced by the argv parser. Each maps to a clear stderr message before exiting non-zero.

/// Errors surfaced by the argv parser. Each maps to a clear stderr
/// message the binary entry can render before exiting with a non-
/// zero status.
#[derive(Debug, thiserror::Error)]
pub enum CliParseError {
    /// `ssh-mcp-tail` was invoked without any subcommand.
    #[error("no subcommand provided (expected `daemon`, `run`, or `shell`)")]
    MissingSubcommand,
    /// User passed a subcommand we don't recognise.
    #[error("unknown subcommand: {0}")]
    UnknownSubcommand(String),
    /// User passed a flag we don't recognise.
    #[error("unknown flag: {0}")]
    UnknownFlag(String),
    /// A required flag is missing.
    #[error("missing required flag {0}")]
    MissingFlag(&'static str),
    /// A flag was provided without a value.
    #[error("flag {0} requires a value")]
    MissingFlagValue(&'static str),
    /// Value attached to a numeric flag could not be parsed.
    #[error("could not parse {0} as integer: {1}")]
    ParseIntFailed(String, String),
    /// User asked for `--help`. The binary entry prints the help text
    /// and exits with status 0.
    #[error("help requested")]
    HelpRequested,
    /// User asked for `--version`. The binary entry prints the version
    /// and exits with status 0.
    #[error("version requested")]
    VersionRequested,
}
