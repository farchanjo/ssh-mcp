//! Attribute-preservation flags carried in the public `SshRsyncArgs::opts.preserve` surface (ADR 0011).

use serde::{Deserialize, Serialize};
/// Attribute-preservation flags carried in the public
/// `SshRsyncArgs::opts.preserve` surface (ADR 0011 § Tool surface).
///
/// Field semantics mirror the rsync long flags:
/// - `perms` — `-p`
/// - `mtime` — `-t`
/// - `owner` — `-o` (root only on remote)
/// - `group` — `-g`
/// - `links` — `-l` (symlinks)
/// - `hardlinks` — `-H`
/// - `sparse` — `-S`
/// - `devices` — `-D` (root only)
///
/// `Default` matches `rsync -a` minus `-D` and minus `-H` so the safe
/// path stays root-free; opt-in via the explicit fields.
#[expect(
    clippy::struct_excessive_bools,
    reason = "field-by-field 1:1 mirror of rsync preserve flags; collapsing to a bitmask would lose serde / schemars docstrings and force every host-side caller through the same bit positions. The struct is a value object, not a state machine."
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PreserveFlags {
    /// Preserve POSIX mode bits (`-p`).
    pub perms: bool,
    /// Preserve modification time (`-t`).
    pub mtime: bool,
    /// Preserve numeric owner (`-o`; root only on remote).
    pub owner: bool,
    /// Preserve numeric group (`-g`).
    pub group: bool,
    /// Preserve symbolic links as-is, never follow (`-l`).
    pub links: bool,
    /// Preserve hard-link graph (`-H`).
    pub hardlinks: bool,
    /// Preserve sparse holes (`-S`).
    pub sparse: bool,
    /// Preserve block / character devices, fifos, sockets (`-D`; root
    /// only on remote).
    pub devices: bool,
}

impl Default for PreserveFlags {
    /// Defaults match `rsync -a` minus `-D` minus `-H` — preserve
    /// perms, mtime, owner, group, and symlinks. Hard links and
    /// devices stay opt-in so a non-root deploy never silently fails
    /// to preserve them; sparse is opt-in too because per-block sparse
    /// preservation requires a transport-specific code path.
    fn default() -> Self {
        Self {
            perms: true,
            mtime: true,
            owner: true,
            group: true,
            links: true,
            hardlinks: false,
            sparse: false,
            devices: false,
        }
    }
}

impl PreserveFlags {
    /// Build the `rsync -a` baseline (perms + mtime + owner + group +
    /// links). Exists alongside [`Default::default`] purely for
    /// documentation: callers asking for "rsync -a semantics" read the
    /// constructor name without skimming the field defaults.
    #[must_use]
    pub const fn archive() -> Self {
        Self {
            perms: true,
            mtime: true,
            owner: true,
            group: true,
            links: true,
            hardlinks: false,
            sparse: false,
            devices: false,
        }
    }

    /// Build the strictest preservation mask (every field on). Useful
    /// for root-to-root mirrors where the host tree must be byte- and
    /// inode-identical end-to-end.
    #[must_use]
    pub const fn all() -> Self {
        Self {
            perms: true,
            mtime: true,
            owner: true,
            group: true,
            links: true,
            hardlinks: true,
            sparse: true,
            devices: true,
        }
    }

    /// Build the "no preservation" mask — copy bytes only. Mirrors
    /// `rsync -r` without any of the `-a` extras.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            perms: false,
            mtime: false,
            owner: false,
            group: false,
            links: false,
            hardlinks: false,
            sparse: false,
            devices: false,
        }
    }
}
