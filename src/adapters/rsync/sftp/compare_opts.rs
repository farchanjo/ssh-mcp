//! Comparator options.

use crate::adapters::rsync::preserve_flags::PreserveFlags;
/// Comparator options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompareOpts {
    /// `--delete` — remove destination entries missing from source.
    pub delete: bool,
    /// `--checksum` — compare by content hash even when size+mtime match
    /// (the SFTP transport flags this back to the use-case layer; it is
    /// surfaced here only so the comparator does NOT skip files it would
    /// otherwise have skipped).
    pub force_transfer: bool,
    /// Attribute-preservation mask.
    pub preserve: PreserveFlags,
}
