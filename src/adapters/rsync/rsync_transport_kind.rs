//! Transport tier the host selected for this session. Pinned in the first `SessionStarted` event.

use serde::{Deserialize, Serialize};
/// Transport tier the host selected for this session. Pinned in the
/// first `SessionStarted` event so subscribers can render the path
/// (`Wire` = rsync v31 wire-compat client, `Sftp` = SFTP fallback).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RsyncTransportKind {
    /// Tier 1 — wire-compat client speaking rsync protocol v31 to a
    /// remote `rsync --server` process.
    Wire,
    /// Tier 2 — SFTP fallback driving plain `readdir` + `stat` +
    /// `read` + `write` + `setstat` against the remote SFTP server,
    /// no remote helper required.
    Sftp,
}
