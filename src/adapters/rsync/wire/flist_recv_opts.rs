//! Per-recv options. Mirrors the subset of `sess->opts` the `flist_recv` path consults.

/// Per-recv options. Mirrors the subset of `sess->opts` the
/// `flist_recv` path consults.
#[derive(Debug, Clone, Copy, Default)]
pub struct FlistRecvOpts {
    /// Set when the peer is sending uid bytes per entry (rsync `-o`).
    pub preserve_uids: bool,
    /// Set when the peer is sending gid bytes per entry (rsync `-g`).
    pub preserve_gids: bool,
    /// Set when the peer is sending symlink-target bytes for `S_ISLNK`
    /// entries (rsync `-l`).
    pub preserve_links: bool,
}
