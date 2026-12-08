//! Reason a per-file step was skipped without crossing the wire.

use serde::{Deserialize, Serialize};
/// Reason a per-file step was skipped without crossing the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    /// Source and destination matched on size + mtime (the default
    /// rsync heuristic).
    SizeMatch,
    /// Source and destination matched on size + mtime when caller
    /// requested a `verify_checksum=false` policy.
    MtimeMatch,
    /// `--dry-run` mode: would-be op recorded for diagnostics, no
    /// destructive side-effect.
    DryRun,
}
