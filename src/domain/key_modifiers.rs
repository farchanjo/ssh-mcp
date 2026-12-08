//! Modifier flags applied on top of a [`crate::domain::keys::ShellKey`].

/// Modifier flags applied on top of a [`crate::domain::keys::ShellKey`].
///
/// All flags default to `false`. Use [`KeyModifiers::is_empty`] to detect
/// the no-modifier case.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyModifiers {
    /// Shift modifier.
    pub shift: bool,
    /// Alt / Meta modifier.
    pub alt: bool,
    /// Ctrl modifier.
    pub ctrl: bool,
}

impl KeyModifiers {
    /// `true` when no modifier is set.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        !self.shift && !self.alt && !self.ctrl
    }

    /// xterm modifier code: `1 + shift + 2*alt + 4*ctrl`. Returns `1` when
    /// no modifier is active (which xterm omits in the encoded sequence).
    #[must_use]
    pub const fn xterm_code(self) -> u8 {
        let mut code: u8 = 1;
        if self.shift {
            code += 1;
        }
        if self.alt {
            code += 2;
        }
        if self.ctrl {
            code += 4;
        }
        code
    }
}
