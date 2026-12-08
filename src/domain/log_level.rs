//! Log-level filter for a lane.

use serde::{Deserialize, Serialize};

/// Log-level filter for a lane.
///
/// Placeholder for Phase 3 wiring; only the [`crate::domain::filter_rule::FilterRule::Regex`]
/// arm is honoured by the Phase 2 adapter, but the variant exists
/// so the wire surface stays stable across phases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    /// Filter to events tagged at warn or above.
    Warn,
    /// Filter to events tagged at error.
    Error,
    /// Filter to events tagged at info or above.
    Info,
    /// Filter to events tagged at debug or above.
    Debug,
}
