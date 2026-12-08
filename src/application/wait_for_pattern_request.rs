//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::shell_id::ShellId;
use std::time::Duration;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone)]
pub struct WaitForPatternRequest {
    /// `SHELL_ID` returned from `ssh_shell_open`.
    pub shell_id: ShellId,
    /// 1..=16 substring patterns. The first match wins (earliest position
    /// in the buffer; ties broken by the order of this slice). Each pattern
    /// must be ≤1024 bytes.
    pub patterns: Vec<String>,
    /// Maximum time to block. `None` defers to [`crate::application::wait_for_pattern::DEFAULT_TIMEOUT`]; capped
    /// at [`crate::application::wait_for_pattern::MAX_TIMEOUT`].
    pub timeout: Option<Duration>,
    /// Optional cap on bytes returned in [`crate::application::wait_for_pattern_outcome::WaitForPatternOutcome::data`].
    /// `None` returns the full snapshot (the inbound adapter is
    /// responsible for clamping in the v3 schema, but the use case honours
    /// the field when supplied so callers can shave allocation cost).
    /// Truncation preserves the *tail* (most recent bytes), matching v3
    /// `render_output_block` semantics.
    pub max_output_bytes: Option<usize>,
    /// Whether the matched prefix should be drained from the rolling
    /// buffer after returning. The use case does not perform the drain
    /// itself — the rolling buffer lives in the shell aggregate, not in
    /// this use case's port surface — but the field is preserved on the
    /// DTO so the inbound adapter can pass it through to a future
    /// `drain_shell` port (recorded here for forward compatibility).
    pub clear: bool,
}
