//! Inbound DTO. Built by the rmcp tool wrapper (etapa H16).

use crate::domain::key_modifiers::KeyModifiers;
use crate::domain::keys::ShellKey;
use crate::domain::shell_id::ShellId;

/// Inbound DTO. Built by the rmcp tool wrapper (etapa H16).
#[derive(Debug, Clone)]
pub struct SendKeyRequest {
    /// Target shell.
    pub shell_id: ShellId,
    /// Named keystroke to send.
    pub key: ShellKey,
    /// Modifier flags applied on top of [`Self::key`].
    pub modifiers: KeyModifiers,
    /// How many times to send the encoded payload back-to-back. Must lie
    /// in `1..=64`.
    pub repeat: u8,
}
