//! v4 inbound MCP layer — wires the rmcp `ServerHandler` to the use case
//! container produced by [`crate::composition::UseCases`].
//!
//! ## Module shape
//!
//! - [`server`] — the [`server::McpSshServer`] struct (the rmcp
//!   `ServerHandler` host).
//! - [`tool_router`] — the `#[tool_router]` impl populating the 36 tool
//!   fns (35 without `port_forward`) + the matching
//!   `#[tool_handler] impl ServerHandler` block.
//! - [`resource_handlers`] — adapters between rmcp `resources/*` payloads
//!   and the corresponding `crate::application::*_resource` use cases.
//! - [`peer_handle`] — re-exports the
//!   [`crate::adapters::notifier::rmcp_peer_handle::RmcpPeerHandle`] +
//!   [`crate::adapters::notifier::rmcp_peer::PeerTable`] used by the
//!   subscribe/read paths.
//! - [`args`] — H16 stub argument structs (one per tool); H17 fills v3
//!   parity.
//!
//! ## H16 scope
//!
//! - Compiles end-to-end with both the production binary
//!   ([`crate::composition::prod`]) and the rmcp transport.
//! - Each tool fn returns `TODO H17: render <tool>` so the runtime is
//!   reachable; H17 fills the v3 markdown body.
//! - Each resource handler returns minimal placeholder contents; H17
//!   wires the v3 `_meta` cursor envelope.

pub mod args;
pub mod error_detail;
pub mod helpers;
pub mod idempotency;
pub mod idempotency_outcome;
pub mod initial_buffer_peek;
pub mod key_outcome;
pub mod leak_warn_bridge;
pub mod noop_id_lister;
pub mod peer_handle;
pub mod progress;
pub mod prompts;
pub mod render;
pub mod resource_handlers;
pub mod resource_templates;
pub mod results;
pub mod serial_close_result;
pub mod serial_list_open_result;
pub mod serial_list_ports_result;
pub mod serial_open_entry;
pub mod serial_open_result;
pub mod serial_press_result;
pub mod serial_write_result;
pub mod server;
pub mod ssh_disconnect_agent_result;
pub mod ssh_disconnect_result;
pub mod ssh_download_result;
pub mod ssh_exec_cancel_result;
pub mod ssh_exec_output_result;
pub mod ssh_exec_result;
pub mod ssh_forward_result;
pub mod ssh_run_result;
pub mod ssh_sessions_result;
pub mod ssh_shell_close_result;
pub mod ssh_shell_open_result;
pub mod ssh_shell_press_result;
pub mod ssh_shell_read_result;
pub mod ssh_shell_wait_for_result;
pub mod ssh_shell_write_result;
pub mod ssh_transfer_progress_result;
pub mod ssh_upload_result;
pub mod suggestions;
pub mod tool_router;
