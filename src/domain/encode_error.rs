//! Errors returned by [`crate::domain::keys::ShellKey::encode`].

use crate::domain::key_modifiers::KeyModifiers;

/// Errors returned by [`crate::domain::keys::ShellKey::encode`].
#[derive(Debug, PartialEq, Eq)]
pub enum EncodeError {
    /// The key cannot accept the requested modifier combination.
    ///
    /// `key_label` carries the `snake_case` identifier (matches the serde
    /// rename, e.g. `"ctrl_c"`). `requested` carries the modifier set the
    /// caller asked for so the error message can echo it verbatim.
    ModifierNotAllowed {
        /// Stable key identifier in `snake_case` form.
        key_label: &'static str,
        /// Modifier combination that was rejected.
        requested: KeyModifiers,
    },
}
