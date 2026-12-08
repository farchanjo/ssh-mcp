//! Walker driven by an [`RsyncSftpFsPort`].

use crate::adapters::rsync::sftp::walker::RsyncEntry;
use crate::adapters::rsync::types::FileKind;
use crate::domain::error::DomainError;
use crate::domain::ids::SessionId;
use crate::ports::remote_dir_entry::RemoteDirEntry;
use crate::ports::remote_metadata::RemoteMetadata;
use crate::ports::rsync_sftp_fs::RsyncSftpFsPort;
use globset::GlobSet;
use std::sync::Arc;
/// Walker driven by an [`RsyncSftpFsPort`].
#[derive(Debug)]
pub struct SftpWalker<F> {
    fs: Arc<F>,
    excludes: GlobSet,
    includes: GlobSet,
    file_list_limit: u64,
}

impl<F> SftpWalker<F>
where
    F: RsyncSftpFsPort + 'static,
{
    /// Build a walker.
    #[must_use]
    pub const fn new(
        fs: Arc<F>,
        excludes: GlobSet,
        includes: GlobSet,
        file_list_limit: u64,
    ) -> Self {
        Self {
            fs,
            excludes,
            includes,
            file_list_limit,
        }
    }

    /// Walk `root` recursively.
    ///
    /// # Errors
    ///
    /// Returns [`DomainError::Sftp`] for any underlying SFTP error and
    /// [`DomainError::RsyncFileListTooLarge`] when the entry budget is
    /// exhausted.
    pub async fn walk(
        &self,
        session_id: &SessionId,
        root: &str,
    ) -> Result<Vec<RsyncEntry>, DomainError> {
        let mut out: Vec<RsyncEntry> = Vec::new();
        let mut worklist: Vec<(String, String)> = vec![(root.to_string(), String::new())];
        while let Some((abs_path, rel_path)) = worklist.pop() {
            self.walk_one_dir(session_id, &abs_path, &rel_path, &mut out, &mut worklist)
                .await?;
        }
        Ok(out)
    }

    async fn walk_one_dir(
        &self,
        session_id: &SessionId,
        abs_path: &str,
        rel_path: &str,
        out: &mut Vec<RsyncEntry>,
        worklist: &mut Vec<(String, String)>,
    ) -> Result<(), DomainError> {
        let entries = self.fs.readdir(session_id, abs_path).await?;
        for entry in entries {
            let child_rel = join_rel(rel_path, &entry.name);
            if !self.is_included(&child_rel, entry.is_dir) {
                continue;
            }
            let child_abs = join_abs(abs_path, &entry.name);
            let rsync_entry = self
                .build_entry(session_id, &child_abs, &child_rel, &entry)
                .await?;
            let is_dir = matches!(rsync_entry.kind, FileKind::Directory);
            out.push(rsync_entry);
            if u64::try_from(out.len()).unwrap_or(u64::MAX) > self.file_list_limit {
                return Err(DomainError::RsyncFileListTooLarge {
                    limit: self.file_list_limit,
                });
            }
            if is_dir {
                worklist.push((child_abs, child_rel));
            }
        }
        Ok(())
    }

    fn is_included(&self, rel_path: &str, _is_dir: bool) -> bool {
        let excluded = !self.excludes.is_empty() && self.excludes.is_match(rel_path);
        if !excluded {
            return true;
        }
        // Excluded — but a non-empty include set may rescue it.
        if self.includes.is_empty() {
            return false;
        }
        self.includes.is_match(rel_path)
    }

    async fn build_entry(
        &self,
        session_id: &SessionId,
        abs_path: &str,
        rel_path: &str,
        dir_entry: &RemoteDirEntry,
    ) -> Result<RsyncEntry, DomainError> {
        let kind = if dir_entry.is_symlink {
            FileKind::Symlink
        } else if dir_entry.is_dir {
            FileKind::Directory
        } else {
            FileKind::File
        };
        let link_target = if dir_entry.is_symlink {
            Some(self.fs.read_link(session_id, abs_path).await?)
        } else {
            None
        };
        Ok(RsyncEntry {
            rel_path: rel_path.to_string(),
            kind,
            meta: RemoteMetadata {
                size: dir_entry.size,
                mode: dir_entry.mode,
                mtime: dir_entry.mtime,
                uid: dir_entry.uid,
                gid: dir_entry.gid,
                is_dir: dir_entry.is_dir,
                is_symlink: dir_entry.is_symlink,
            },
            link_target,
        })
    }
}

fn join_abs(parent: &str, name: &str) -> String {
    if parent.ends_with('/') {
        return format!("{parent}{name}");
    }
    format!("{parent}/{name}")
}

fn join_rel(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        return name.to_string();
    }
    format!("{parent}/{name}")
}
