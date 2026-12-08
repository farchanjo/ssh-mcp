//! Live handle returned by a successful port-forward open.

/// Live handle returned by [`crate::ports::ssh_client::LocalSshClientPort::open_forward`].
///
/// The adapter owns the listener + per-connection tasks; the handle
/// exists so the use case can persist `bound_addr` for diagnostics
/// without depending on the concrete adapter type.
#[derive(Debug, Clone)]
pub struct ForwardHandle {
    /// Address the listener actually bound to (e.g. `0.0.0.0:8080`).
    pub bound_addr: String,
}
