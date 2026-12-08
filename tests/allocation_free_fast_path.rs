//! Warm producer paths of the subscription registry must not allocate.
//!
//! The test binary installs a counting global allocator, warms one resource
//! so every hot map holds its key, and then asserts that `next_seq`, `poke`,
//! `record_bytes` and `record_tail_bytes` perform zero heap allocations.
//! A cold key must still allocate its map entry. The binary owns the
//! allocator, so the counter is not shared with any other test target.

#![allow(
    unsafe_code,
    reason = "a #[global_allocator] is an unsafe impl by definition"
)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ssh_mcp::domain::error::DomainError;
use ssh_mcp::domain::inline_payload::InlinePayload;
use ssh_mcp::ports::notifier::{NotifierPort, PeerHandle};
use tokio::task;

struct CountingAllocator;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

/// Number of allocation calls observed so far.
fn allocations() -> usize {
    ALLOCATIONS.load(Ordering::Relaxed)
}

// SAFETY: every method delegates to `System` with the same arguments.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: delegated to the system allocator.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the pointer came from `System` with `layout`.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: the pointer came from `System` with `layout`.
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: delegated to the system allocator.
        unsafe { System.alloc_zeroed(layout) }
    }
}

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

#[derive(Debug)]
struct StubNotifier;

impl NotifierPort for StubNotifier {
    async fn notify_resource_updated(
        &self,
        peer: Arc<dyn PeerHandle>,
        uri: &str,
    ) -> Result<(), DomainError> {
        let _ = (peer, uri);
        task::yield_now().await;
        Ok(())
    }

    async fn notify_ssh_output(
        &self,
        peer: Arc<dyn PeerHandle>,
        payload: InlinePayload,
    ) -> Result<(), DomainError> {
        let _ = (peer, payload);
        task::yield_now().await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ssh_mcp::adapters::id_generator::uuid::UuidIds;
    use ssh_mcp::adapters::subscription::lane_bridge::LaneFanoutBridge;
    use ssh_mcp::adapters::subscription::memory_registry::MemoryRegistry;
    use ssh_mcp::adapters::subscription::subscriber_lane::SubscriberLaneAdapter;
    use ssh_mcp::domain::filter_rule::FilterRule;
    use ssh_mcp::domain::lag_policy::LagPolicy;
    use ssh_mcp::domain::subscription_lifetime::SubscriptionLifetime;
    use ssh_mcp::ports::lane_policy::LanePolicy;
    use ssh_mcp::ports::local_subscriber_lane_async::SubscriberLaneAsync;
    use ssh_mcp::ports::resource_kind::ResourceKind;
    use ssh_mcp::ports::subscriber_registry::SubscriberRegistryPort;

    use super::{StubNotifier, allocations};

    const ROUNDS: usize = 8;

    fn lane_policy() -> LanePolicy {
        LanePolicy {
            lag_policy: LagPolicy::Snapshot,
            lifetime: SubscriptionLifetime::Manual,
            filter: FilterRule::None,
            buffer_size: 16,
            peer: None,
        }
    }

    #[test]
    fn warm_producer_paths_allocate_nothing() {
        let registry = MemoryRegistry::new(Arc::new(StubNotifier));
        let warm = ResourceKind::Shell;
        // Warm every hot map so the measured calls only look keys up.
        let _ = registry.next_seq(warm, "warm");
        registry.poke(warm, "warm");
        registry.record_bytes(warm, "warm", 64);
        registry.record_tail_bytes(warm, "warm", b"tail");

        let before = allocations();
        for _ in 0..ROUNDS {
            let _ = registry.next_seq(warm, "warm");
            registry.poke(warm, "warm");
            registry.record_bytes(warm, "warm", 64);
            registry.record_tail_bytes(warm, "warm", b"tail");
        }
        let allocated = allocations().saturating_sub(before);
        assert_eq!(
            allocated, 0,
            "the warm producer path allocated {allocated} time(s) over {ROUNDS} rounds"
        );

        let cold_before = allocations();
        let _ = registry.next_seq(ResourceKind::Command, "cold");
        assert!(
            allocations() > cold_before,
            "a cold key must allocate its map entry"
        );
    }

    #[tokio::test]
    async fn warm_producer_paths_allocate_nothing_with_a_real_bridge() {
        // A real fanout bridge with a non-inline lane must keep the
        // producer path allocation-free: the inline gate short-circuits
        // before the URI formatting and the lane fan-out.
        let notifier = Arc::new(StubNotifier);
        let registry = MemoryRegistry::new(Arc::clone(&notifier));
        let lanes = SubscriberLaneAdapter::new(Arc::new(UuidIds), 16, 8, 64);
        registry.install_lane_bridge(LaneFanoutBridge::new(
            Arc::clone(&lanes),
            Arc::clone(&notifier),
        ));
        let warm = ResourceKind::Shell;
        lanes
            .open_lane(
                "shell://warm/output".to_string(),
                warm,
                "warm".to_string(),
                lane_policy(),
            )
            .await
            .unwrap();
        assert!(!lanes.has_inline_lanes(), "the lane must stay opt-out");

        // Warm every hot map so the measured calls only look keys up.
        let _ = registry.next_seq(warm, "warm");
        registry.record_bytes(warm, "warm", 64);
        registry.record_tail_bytes(warm, "warm", b"tail");

        let before = allocations();
        for _ in 0..ROUNDS {
            let _ = registry.next_seq(warm, "warm");
            registry.record_bytes(warm, "warm", 64);
            registry.record_tail_bytes(warm, "warm", b"tail");
        }
        let allocated = allocations().saturating_sub(before);
        assert_eq!(
            allocated, 0,
            "the warm producer path allocated {allocated} time(s) over {ROUNDS} rounds"
        );
    }
}
