//! Single resource entry surfaced to the inbound adapter.

use crate::domain::command_id::CommandId;
use crate::domain::forward_id::ForwardId;
use crate::domain::ids::SessionId;
use crate::domain::shell_id::ShellId;
use crate::domain::transfer_direction::TransferDirection;
use crate::domain::transfer_id::TransferId;

/// Single resource entry surfaced to the inbound adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceListing {
    /// `shell://<shell_id>/output` — interactive PTY output buffer.
    Shell {
        /// Canonical URI.
        uri: String,
        /// Shell identifier.
        shell_id: ShellId,
        /// Owning session.
        session_id: SessionId,
        /// Negotiated `TERM` value.
        term_type: String,
    },
    /// `command://<command_id>/output` — async command output stream.
    Command {
        /// Canonical URI.
        uri: String,
        /// Command identifier.
        command_id: CommandId,
        /// Verbatim shell command line.
        command: String,
        /// Owning session.
        session_id: SessionId,
    },
    /// `transfer://<transfer_id>/progress` — point-in-time SFTP progress.
    Transfer {
        /// Canonical URI.
        uri: String,
        /// Transfer identifier.
        transfer_id: TransferId,
        /// Direction of the transfer.
        direction: TransferDirection,
        /// Owning session.
        session_id: SessionId,
    },
    /// `session://<session_id>/health` — SSH session health snapshot.
    Session {
        /// Canonical URI.
        uri: String,
        /// Session identifier.
        session_id: SessionId,
        /// Resolved `host:port`.
        host: String,
        /// Last known health flag (`None` when never probed).
        healthy: Option<bool>,
    },
    /// `forward://<forward_id>/events` — port-forward event log.
    ///
    /// Always present so the resource enumerator has a single shape. When
    /// the `port_forward` feature is disabled the forward repository stays
    /// empty, so this variant is simply never produced.
    Forward {
        /// Canonical URI.
        uri: String,
        /// Forwarder identifier.
        forward_id: ForwardId,
        /// Local listener port.
        local_port: u16,
        /// Remote endpoint string `<host>:<port>`.
        remote: String,
        /// Owning session.
        session_id: SessionId,
    },
}
