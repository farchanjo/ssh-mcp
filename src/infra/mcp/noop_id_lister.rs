//! [`IdLister`] that always returns empty lists. Used when the inbound layer was built without repository wiring.

use crate::infra::mcp::tool_router::IdFuture;
use crate::infra::mcp::tool_router::IdLister;
/// [`IdLister`] that always returns empty lists. Used when the inbound
/// layer was built without repository wiring (e.g. a unit test that
/// only exercises the rendering path).
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopIdLister;

impl IdLister for NoopIdLister {
    fn list_sessions(&self) -> IdFuture<'_> {
        Box::pin(async { Vec::new() })
    }
    fn list_shells(&self) -> IdFuture<'_> {
        Box::pin(async { Vec::new() })
    }
    fn list_commands(&self) -> IdFuture<'_> {
        Box::pin(async { Vec::new() })
    }
    fn list_transfers(&self) -> IdFuture<'_> {
        Box::pin(async { Vec::new() })
    }
    #[cfg(feature = "port_forward")]
    fn list_forwards(&self) -> IdFuture<'_> {
        Box::pin(async { Vec::new() })
    }
}
