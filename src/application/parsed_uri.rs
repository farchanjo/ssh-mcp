//! Parsed view of a ssh-mcp resource URI.

use crate::application::cursor_mode::CursorMode;
use crate::ports::resource_kind::ResourceKind;

/// Parsed view of a ssh-mcp resource URI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedUri {
    /// Resource scheme.
    pub kind: ResourceKind,
    /// Resource id portion of the URI.
    pub id: String,
    /// Cursor mode requested by the caller.
    pub cursor: CursorMode,
}
