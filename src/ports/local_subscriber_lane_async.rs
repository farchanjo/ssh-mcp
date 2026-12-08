//! Async slice of the per-`SubId` lane registry.

use crate::domain::error::DomainError;
use crate::domain::filter_rule::FilterRule;
use crate::domain::subscription::SubId;
use crate::ports::lane_policy::LanePolicy;
use crate::ports::resource_kind::ResourceKind;

/// Async slice of the per-`SubId` lane registry.
#[trait_variant::make(SubscriberLaneAsync: Send)]
pub trait LocalSubscriberLaneAsync: Sync {
    /// Register a fresh lane.
    ///
    /// # Errors
    ///
    /// - [`DomainError::MaxSubsPerUriExceeded`] when the per-URI cap
    ///   is reached.
    /// - [`DomainError::MaxSubsTotalExceeded`] when the global cap is
    ///   reached.
    /// - [`DomainError::InvalidLagPolicy`] / [`DomainError::InvalidLifetime`]
    ///   when validation fails (regex compile, etc).
    async fn open_lane(
        &self,
        uri: String,
        kind: ResourceKind,
        resource_id: String,
        policy: LanePolicy,
    ) -> Result<SubId, DomainError>;

    /// Close `sub_id`. Idempotent.
    ///
    /// # Errors
    ///
    /// Returns [`DomainError::SubNotFound`] when the lane does not
    /// exist (so callers can distinguish "already closed" from
    /// "never existed" if they care).
    async fn close_lane(&self, sub_id: &SubId) -> Result<(), DomainError>;

    /// Pause drain on `sub_id`. Subsequent events accumulate in the
    /// mpsc until [`Self::resume_lane`].
    ///
    /// # Errors
    ///
    /// Returns [`DomainError::SubNotFound`] for unknown lanes.
    async fn pause_lane(&self, sub_id: &SubId) -> Result<(), DomainError>;

    /// Resume drain on `sub_id`.
    ///
    /// Returns `true` when the lane was paused and this call flipped it,
    /// `false` when it was already running.
    ///
    /// # Errors
    ///
    /// Returns [`DomainError::SubNotFound`] for unknown lanes.
    async fn resume_lane(&self, sub_id: &SubId) -> Result<bool, DomainError>;

    /// Hot-reload the lane filter.
    ///
    /// # Errors
    ///
    /// - [`DomainError::SubNotFound`] for unknown lanes.
    /// - [`DomainError::InvalidArgument`] when the regex fails to
    ///   compile.
    async fn set_filter(&self, sub_id: &SubId, filter: FilterRule) -> Result<(), DomainError>;

    /// Re-emit the lane buffer starting at `cursor` (within the
    /// adapter's replay window).
    ///
    /// # Errors
    ///
    /// Returns [`DomainError::SubNotFound`] for unknown lanes.
    async fn replay_from_cursor(&self, sub_id: &SubId, cursor: u64) -> Result<(), DomainError>;
}
