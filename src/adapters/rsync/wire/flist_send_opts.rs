//! Per-send options. Mirrors the subset of `sess->opts` the `flist_send` path consults.

/// Per-send options. Mirrors the subset of `sess->opts` the
/// `flist_send` path consults.
#[derive(Debug, Clone, Copy, Default)]
pub struct FlistSendOpts {
    /// Set when the peer wants per-entry uid bytes (rsync `-o`).
    pub preserve_uids: bool,
    /// Set when the peer wants per-entry gid bytes (rsync `-g`).
    pub preserve_gids: bool,
    /// Set when the peer wants symlink-target bytes for `S_ISLNK`
    /// entries (rsync `-l`).
    pub preserve_links: bool,
}
