//! Pure domain layer for the v4 hexagonal core.
//!
//! Modules under `domain/` MUST NOT import `tokio`, `russh`, `rmcp`, `axum`,
//! or `dashmap`. Allowed dependencies are limited to `std`, `serde`,
//! `serde_json`, `chrono`, `thiserror`, `schemars`, and `bytes` so the layer
//! can be exercised by adapter-free unit tests and reused across binaries.

pub mod address;
pub mod address_error;
pub mod agent_id;
pub mod agent_socket_path;
pub mod auth;
pub mod auth_error;
pub mod command;
pub mod command_id;
pub mod command_request;
pub mod command_status;
pub mod command_status_filter;
pub mod credentials;
pub mod encode_error;
pub mod error;
pub mod events;
pub mod file_outcome;
pub mod filter_rule;
pub mod forward;
pub mod forward_event;
pub mod forward_id;
pub mod forward_status;
pub mod health_event;
pub mod identity;
pub mod ids;
pub mod inline_payload;
pub mod key_modifiers;
pub mod keys;
pub mod lag_policy;
pub mod lifecycle;
pub mod lifecycle_policy;
pub mod lifecycle_snapshot;
pub mod log_level;
pub mod output_chunk;
pub mod peer_id;
pub mod policy;
pub mod progress_event;
pub mod ringbuffer;
pub mod rsync;
pub mod rsync_counters;
pub mod rsync_ids;
pub mod rsync_stats;
pub mod rsync_status;
pub mod serial_id;
pub mod session;
pub mod shell;
pub mod shell_id;
pub mod shell_status;
pub mod shell_terminal;
pub mod subscriber_stats;
pub mod subscription;
pub mod subscription_lifetime;
pub mod terminal_status;
pub mod transfer;
pub mod transfer_direction;
pub mod transfer_id;
pub mod transfer_status;
