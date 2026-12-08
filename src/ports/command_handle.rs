//! Streaming handle returned by `execute_async`.

use crate::domain::command::CommandEntity;

/// Streaming handle returned by `execute_async`.
///
/// Use cases consume both the snapshot entity and a stream of
/// [`crate::domain::output_chunk::OutputChunk`] frames; the concrete
/// stream type is opaque (the use case adapter holds it) so the port
/// stays `Send`-bounded without leaking tokio.
#[derive(Debug)]
pub struct CommandHandle {
    /// Initial entity snapshot (status starts as `Running`).
    pub entity: CommandEntity,
}
