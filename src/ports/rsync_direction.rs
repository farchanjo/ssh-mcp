//! Direction of the sync.

/// Direction of the sync.
///
/// Picked at use-case time before
/// [`crate::ports::rsync_transport::LocalRsyncTransportPort::start_session`]
/// is called. The Wire transport branches on this to decide whether to
/// drive `rsync --server` (push, our process is the sender) or
/// `rsync --server --sender` (pull, our process is the receiver). The
/// SFTP transport ignores the field — its planner walks both trees and
/// the comparator independently classifies push vs pull.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RsyncDirection {
    /// Local (`src`) → remote (`dst`).
    #[default]
    Push,
    /// Remote (`src`) → local (`dst`).
    Pull,
}
