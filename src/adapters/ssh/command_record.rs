//! Adapter-internal record bound to one async command id.

use crate::adapters::ssh::internal::running_command::RunningCommand;
use crate::domain::ids::SessionId;
use std::fmt;
use std::sync::Arc;
/// Adapter-internal record bound to one async command id.
pub(crate) struct CommandRecord {
    /// Owning session — used to scope cancellation by tooling that
    /// might want to walk every command for a given session.
    #[allow(
        dead_code,
        reason = "session linkage will drive bulk-cancellation when the use cases land in H10-H15"
    )]
    pub(crate) session_id: SessionId,
    /// v3 lock-free command state. Holding the `Arc` here keeps the
    /// background reader task alive for the duration of the command.
    /// Exposed `pub(crate)` so the sibling
    /// [`crate::adapters::output_stream::russh_output::RusshOutputAdapter`]
    /// can snapshot `output_history` without going through the trait
    /// boundary.
    pub(crate) running: Arc<RunningCommand>,
}

impl fmt::Debug for CommandRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommandRecord")
            .field("session_id", &self.session_id)
            .field("running", &"<RunningCommand>")
            .finish()
    }
}
