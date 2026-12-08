//! Adapter-internal record bound to one open PTY shell id.

use crate::adapters::ssh::internal::running_shell::RunningShell;
use crate::adapters::ssh::internal::write_request::WriteRequest;
use crate::domain::ids::SessionId;
use std::fmt;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
/// Adapter-internal record bound to one open PTY shell id.
pub(crate) struct ShellRecord {
    /// Owning session — used to scope bulk-close logic when a
    /// `disconnect` tears the parent session down.
    #[allow(
        dead_code,
        reason = "session linkage will drive bulk-close when the H13 shell-IO use cases land"
    )]
    pub(crate) session_id: SessionId,
    /// Sink for input frames consumed by the dedicated writer task.
    /// `write_shell` clones this and forwards `WriteRequest::Data`;
    /// `close_shell` forwards `WriteRequest::Close`.
    pub(crate) input_tx: mpsc::Sender<WriteRequest>,
    /// Cancellation handle for the writer task. Firing it terminates
    /// the loop so `close_shell` can guarantee teardown even if the
    /// `WriteRequest::Close` frame never reaches the writer (e.g. the
    /// mpsc queue was already torn down by an inactivity sweep).
    pub(crate) cancel_token: CancellationToken,
    /// Lock-free per-shell state. The reader task publishes incoming
    /// PTY bytes into [`RunningShell::history`] (`ArcSwap`) so the
    /// sibling
    /// [`crate::adapters::output_stream::russh_output::RusshOutputAdapter`]
    /// can snapshot stdout without holding any guard.
    pub(crate) running: Arc<RunningShell>,
}

impl fmt::Debug for ShellRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShellRecord")
            .field("session_id", &self.session_id)
            .field("input_tx", &"<mpsc::Sender<WriteRequest>>")
            .field("cancel_token", &self.cancel_token.is_cancelled())
            .field("running", &"<RunningShell>")
            .finish()
    }
}
