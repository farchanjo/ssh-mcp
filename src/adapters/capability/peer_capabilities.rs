//! Atomic capability bit-bag. One `AtomicBool` per supported flag.

use std::sync::atomic::AtomicBool;
/// Atomic capability bit-bag. One `AtomicBool` per supported flag.
///
/// `#[repr(C)]` keeps the field layout stable so a future
/// `repr(transparent)` newtype wrapper or FFI export does not have
/// to re-derive offsets.
#[repr(C)]
#[derive(Debug, Default)]
pub struct PeerCapabilities {
    /// Mirror of [`crate::adapters::capability::registry::CapabilityFlag::InlinePush`].
    pub inline_push: AtomicBool,
}
