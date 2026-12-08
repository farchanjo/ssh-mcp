//! Outbound DTO carrying every resource entry the inbound adapter must

use crate::application::resource_listing::ResourceListing;

/// Outbound DTO carrying every resource entry the inbound adapter must
/// render.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ListResourcesOutcome {
    /// Aggregated entries; ordering is unspecified to match the
    /// underlying [`dashmap::DashMap`] iteration semantics. Inbound
    /// adapters that need a stable ordering must sort by `uri`.
    pub resources: Vec<ResourceListing>,
}
