//! Metadata snapshot the rsync executor applies with setstat.

/// Snapshot of metadata the executor needs to setstat after writing a
/// file or to skip an unchanged entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemoteMetadata {
    /// Size in bytes.
    pub size: u64,
    /// POSIX mode bits.
    pub mode: u32,
    /// Modification time in unix seconds.
    pub mtime: i64,
    /// Numeric owner uid.
    pub uid: u32,
    /// Numeric owner gid.
    pub gid: u32,
    /// Whether the path is a directory.
    pub is_dir: bool,
    /// Whether the path is a symbolic link.
    pub is_symlink: bool,
}
