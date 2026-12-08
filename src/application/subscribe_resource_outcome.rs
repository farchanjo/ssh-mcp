//! Outbound DTO surfacing the canonical URI the inbound adapter must

/// Outbound DTO surfacing the canonical URI the inbound adapter must
/// echo back to the client. The subscription is peer-keyed and owns no
/// lane, so no `SubId` is minted for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscribeResourceOutcome {
    /// Canonical URI (no `?cursor=` — the registry keys against this form).
    pub uri: String,
}
