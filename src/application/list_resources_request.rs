//! Inbound DTO. Currently a unit struct — the v3 surface does not

/// Inbound DTO. Currently a unit struct — the v3 surface does not
/// paginate; H16 may extend this with an opaque cursor parameter.
#[derive(Debug, Default, Clone, Copy)]
pub struct ListResourcesRequest;
