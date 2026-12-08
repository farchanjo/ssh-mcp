//! Polled snapshot summary returned by [`crate::infra::mcp::tool_router::peek_shell_buffer`].

/// Polled snapshot summary returned by [`crate::infra::mcp::tool_router::peek_shell_buffer`].
#[derive(Debug, Clone)]
pub struct InitialBufferPeek {
    /// Head-truncated byte slice ready for rendering.
    pub bytes: Vec<u8>,
    /// `true` when the original snapshot exceeded the head cap.
    pub truncated: bool,
}
