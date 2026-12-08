//! Final status reached by [`crate::application::wait_for_pattern::WaitForPatternUseCase::execute`].

/// Final status reached by [`crate::application::wait_for_pattern::WaitForPatternUseCase::execute`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitForPatternStatus {
    /// One of the patterns matched.
    Matched,
    /// The deadline expired before any pattern matched.
    Timeout,
    /// The shell transitioned to [`crate::domain::shell_status::ShellStatus::Closed`] before any
    /// pattern matched.
    Closed,
}
