//! Filesystem entry yielded by `readdir`.

/// Filesystem entry yielded by [`crate::ports::rsync_sftp_fs::LocalRsyncSftpFsPort::readdir`].
///
/// Mirrors the subset of SFTP `Attributes` the rsync mirror needs;
/// fields the rsync algorithm never inspects (atime, generation, ACL
/// bits) are dropped on the floor so adapter implementations stay
/// minimal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteDirEntry {
    /// File name relative to the directory just read; never includes a
    /// trailing slash.
    pub name: String,
    /// Whether the entry is a directory (drives the BFS recursion).
    pub is_dir: bool,
    /// Whether the entry is a symbolic link (preserved as-is, never
    /// followed).
    pub is_symlink: bool,
    /// Size in bytes (0 for directories).
    pub size: u64,
    /// POSIX mode bits (`S_IFMT` already stripped by the adapter
    /// wherever needed).
    pub mode: u32,
    /// Modification time in unix seconds.
    pub mtime: i64,
    /// Numeric owner uid.
    pub uid: u32,
    /// Numeric owner gid.
    pub gid: u32,
}
