//! Cold-path, dyn-safe shim for lane administration calls.

use crate::domain::error::DomainError;
use crate::domain::filter_rule::FilterRule;
use crate::domain::subscriber_stats::SubscriberStats;
use crate::domain::subscription::SubId;
use crate::ports::inline_lane_counters::InlineLaneCounters;
use crate::ports::lane_policy::LanePolicy;
use crate::ports::resource_kind::ResourceKind;
use crate::ports::sub_summary::SubSummary;
use std::fmt;
use std::future::Future;
use std::pin::Pin;

/// Boxed future returned by [`LaneAdmin`] methods. Aliased so the
/// trait surface stays compact and the absolute-path lint stays
/// happy.
pub type LaneFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Cold-path, dyn-safe shim for lane administration calls.
///
/// Used by the subscribe / unsubscribe use cases AND the v5 Phase 3
/// `ssh_sub_*` tools. Methods box their futures so the use cases can
/// hold a single `Arc<dyn LaneAdmin>` without caring about the
/// concrete adapter type.
///
/// This trait is **not** for the hot path — Phase 2 producers reach
/// the lane through the concrete
/// [`crate::ports::subscriber_lane::SubscriberLanePort`] +
/// [`crate::ports::local_subscriber_lane_async::LocalSubscriberLaneAsync`]
/// surface to keep the per-event path virtual-call free.
pub trait LaneAdmin: fmt::Debug + Send + Sync + 'static {
    /// Open a lane and return its [`SubId`]. Boxed for dyn dispatch.
    fn open(
        &self,
        uri: String,
        kind: ResourceKind,
        resource_id: String,
        policy: LanePolicy,
    ) -> LaneFuture<'_, Result<SubId, DomainError>>;

    /// Close a lane.
    fn close<'a>(&'a self, sub_id: &'a SubId) -> LaneFuture<'a, Result<(), DomainError>>;

    /// Pause drain on `sub_id`. Subsequent events accumulate in the
    /// mpsc until [`Self::resume`].
    fn pause<'a>(&'a self, sub_id: &'a SubId) -> LaneFuture<'a, Result<(), DomainError>>;

    /// Resume drain on `sub_id`.
    ///
    /// Returns `true` when the lane was paused and this call flipped it,
    /// `false` when it was already running. The caller sends the catch-up
    /// notification on `true`.
    fn resume<'a>(&'a self, sub_id: &'a SubId) -> LaneFuture<'a, Result<bool, DomainError>>;

    /// Hot-reload the lane filter.
    fn set_filter<'a>(
        &'a self,
        sub_id: &'a SubId,
        filter: FilterRule,
    ) -> LaneFuture<'a, Result<(), DomainError>>;

    /// Re-emit the lane buffer starting at `cursor` (within the
    /// adapter's replay window).
    fn replay<'a>(
        &'a self,
        sub_id: &'a SubId,
        cursor: u64,
    ) -> LaneFuture<'a, Result<(), DomainError>>;

    /// Snapshot per-lane statistics. Returns `None` for unknown lanes.
    fn stats(&self, sub_id: &SubId) -> Option<SubscriberStats>;

    /// Read-only summary list for `sub_list`.
    fn list(&self) -> Vec<SubSummary>;

    /// ADR 0012 phase 5 -- toggle the inline-push opt-in gate on the
    /// lane identified by `sub_id`. Returns `false` when the lane is
    /// unknown (silent no-op); `true` when the gate was flipped.
    /// Cold-path -- runs once per `sub_open`, never on the producer
    /// path. Sync because the underlying atomic store needs no
    /// `.await`.
    fn set_inline_push(&self, sub_id: &SubId, enabled: bool) -> bool;

    /// ADR 0012 phase 5 -- read the inline counters bundle for
    /// `sub_id`. Returns `None` for unknown lanes. The `inline_push`
    /// flag is `true` iff the lane opted in AND the capability was
    /// honoured at `sub_open` time.
    fn inline_stats(&self, sub_id: &SubId) -> Option<InlineLaneCounters>;
}
