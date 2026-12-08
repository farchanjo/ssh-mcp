//! Bundled handle — cancelling the token + awaiting the task is the canonical shutdown procedure.

use crate::adapters::lifecycle::leak_watcher::LeakWatcher;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
/// Bundled handle — cancelling the token + awaiting the task is the
/// canonical shutdown procedure.
#[derive(Debug)]
pub struct LeakWatcherHandle {
    /// Live watcher (subscribe through it).
    pub watcher: LeakWatcher,
    /// Cancellation token. Flip to stop the scan loop.
    pub cancel: CancellationToken,
    /// `JoinHandle` for the scan task.
    pub task: JoinHandle<()>,
}
