//! Application layer (hexagonal use cases).
//!
//! Use cases orchestrate domain entities through the ports defined in
//! [`crate::ports`]. Inbound DTOs and outbound result enums live alongside
//! each use case so the rmcp tool wrapper (etapa H16) and any other inbound
//! adapter (e.g. a future REST gateway) can drive the use case without
//! reaching into the domain layer.
//!
//! Use cases land incrementally across H10-H15:
//!
//! | Etapa | Use case(s) |
//! |-------|-------------|
//! | H10   | [`connect_session`] — canary establishing the pattern |
//! | H11   | [`disconnect_session`], [`list_sessions`], [`disconnect_agent`] |
//! | H12   | [`execute_command`], [`get_command_output`], [`list_commands`], [`cancel_command`] |
//! | H13   | [`open_shell`], [`write_shell`], [`send_key`], [`read_shell`], [`wait_for_pattern`], [`close_shell`] |
//! | H14   | [`upload_file`], [`download_file`], [`get_transfer_progress`] |
//! | H15   | [`forward_port`] (feature-gated), [`list_resources`], [`read_resource`], [`subscribe_resource`], [`unsubscribe_resource`], [`peer_gc`] |
//!
//! All use cases follow the same shape:
//!
//! - A request DTO carrying validated, port-friendly inputs (no rmcp /
//!   russh / tokio types).
//! - An outcome enum describing every observable result variant the inbound
//!   adapter must render.
//! - A struct with `Arc<Adapter>` fields per port plus a single
//!   `pub async fn execute(&self, req: Request) -> Result<Outcome, DomainError>`
//!   entry point.
//! - Constructed via `new(...)` at the composition root; never instantiated
//!   inline.

pub mod connect_session;
pub mod disconnect_agent;
pub mod disconnect_session;
pub mod list_sessions;

pub mod cancel_command;
pub mod execute_command;
pub mod get_command_output;
pub mod list_commands;

pub mod close_shell;
pub mod open_shell;
pub mod read_shell;
pub mod send_key;
pub mod wait_for_pattern;
pub mod write_shell;

pub mod download_file;
pub mod get_transfer_progress;
pub mod upload_file;

pub mod rsync_sync;
pub mod transport_selector;

pub mod cancel_command_outcome;
pub mod cancel_command_request;
pub mod close_shell_outcome;
pub mod close_shell_request;
pub mod connect_outcome;
pub mod connect_request;
pub mod cursor_mode;
pub mod disconnect_agent_outcome;
pub mod disconnect_agent_request;
pub mod disconnect_outcome;
pub mod disconnect_request;
pub mod download_outcome;
pub mod download_request;
pub mod execute_outcome;
pub mod execute_request;
#[cfg(feature = "port_forward")]
pub mod forward_port;
pub mod forward_port_outcome;
pub mod forward_port_request;
pub mod get_command_output_request;
pub mod get_command_output_result;
pub mod get_transfer_progress_request;
pub mod get_transfer_progress_result;
pub mod list_commands_outcome;
pub mod list_commands_request;
pub mod list_resources;
pub mod list_resources_outcome;
pub mod list_resources_request;
pub mod list_sessions_outcome;
pub mod list_sessions_request;
pub mod open_shell_outcome;
pub mod open_shell_request;
pub mod parse_error;
pub mod parsed_uri;
pub mod peer_gc;
pub mod peer_gc_outcome;
pub mod peer_gc_request;
pub mod read_resource;
pub mod read_resource_outcome;
pub mod read_resource_request;
pub mod read_shell_outcome;
pub mod read_shell_request;
pub mod read_shell_status;
pub mod resource_guard;
pub mod resource_listing;
pub mod rsync_started_outcome;
pub mod rsync_stats_snapshot;
pub mod rsync_sync_deps;
pub mod rsync_sync_request;
pub mod rsync_transport_picked;
pub mod rsync_transport_selection;
pub mod send_key_outcome;
pub mod send_key_request;
pub mod subscribe_resource;
pub mod subscribe_resource_outcome;
pub mod subscribe_resource_request;
pub mod subscription_admin;
pub mod unsubscribe_resource;
pub mod unsubscribe_resource_outcome;
pub mod unsubscribe_resource_request;
pub mod upload_outcome;
pub mod upload_request;
pub mod wait_for_pattern_outcome;
pub mod wait_for_pattern_request;
pub mod wait_for_pattern_status;
pub mod write_shell_outcome;
pub mod write_shell_request;
