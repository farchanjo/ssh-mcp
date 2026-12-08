//! [`ResourceEndSink`] implementation over the legacy registry singleton.
//!
//! Application use cases reach the resource-end operation through this
//! adapter so no application module imports `crate::adapters`. The sink is
//! stateless; every call delegates to [`SUBSCRIPTION_REGISTRY`], which
//! forwards to the hexagonal registry installed by this same composition
//! root.

use crate::adapters::subscription::legacy::ResourceKind as LegacyKind;
use crate::adapters::subscription::legacy::SUBSCRIPTION_REGISTRY;
use crate::ports::resource_end::ResourceEndSink;
use crate::ports::resource_kind::ResourceKind;

/// Map the port resource kind onto the legacy enum.
const fn legacy_kind(kind: ResourceKind) -> LegacyKind {
    match kind {
        ResourceKind::Shell => LegacyKind::Shell,
        ResourceKind::Command => LegacyKind::Command,
        ResourceKind::Transfer => LegacyKind::Transfer,
        ResourceKind::Session => LegacyKind::Session,
        ResourceKind::Forward => LegacyKind::Forward,
        ResourceKind::Serial => LegacyKind::Serial,
        ResourceKind::Rsync => LegacyKind::Rsync,
    }
}

/// End sink backed by the process-wide `SUBSCRIPTION_REGISTRY`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SubscriptionEndSink;

impl ResourceEndSink for SubscriptionEndSink {
    fn end(&self, kind: ResourceKind, id: &str) {
        SUBSCRIPTION_REGISTRY.end_resource(legacy_kind(kind), id);
    }

    fn terminal(&self, kind: ResourceKind, id: &str) {
        let legacy = legacy_kind(kind);
        let _ = SUBSCRIPTION_REGISTRY.next_seq(legacy, id);
        SUBSCRIPTION_REGISTRY.poke(legacy, id);
        SUBSCRIPTION_REGISTRY.end_resource(legacy, id);
    }
}
