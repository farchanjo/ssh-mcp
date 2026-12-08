//! Per-lane filter definition.

use crate::domain::log_level::LogLevel;
use serde::{Deserialize, Serialize};

/// Per-lane filter definition. Phase 2 only honours [`Self::Regex`];
/// [`Self::Level`] is reserved for Phase 3 once events carry a
/// structured level field.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FilterRule {
    /// Forward every event (default).
    #[default]
    None,
    /// Forward events whose payload matches the regex.
    Regex(String),
    /// Forward events at-or-above the level (Phase 3 wiring).
    Level(LogLevel),
}

#[cfg(test)]
mod tests {
    use super::FilterRule;
    use crate::domain::log_level::LogLevel;

    #[test]
    fn filter_rule_default_is_none() {
        assert_eq!(FilterRule::default(), FilterRule::None);
    }

    #[test]
    fn filter_rule_none_round_trips() {
        let rule = FilterRule::None;
        let json = serde_json::to_string(&rule).expect("ser");
        let back: FilterRule = serde_json::from_str(&json).expect("de");
        assert_eq!(back, rule);
    }

    #[test]
    fn filter_rule_regex_round_trips() {
        let rule = FilterRule::Regex("ERROR.*".to_string());
        let json = serde_json::to_string(&rule).expect("ser");
        let back: FilterRule = serde_json::from_str(&json).expect("de");
        assert_eq!(back, rule);
    }

    #[test]
    fn filter_rule_level_round_trips() {
        for level in [
            LogLevel::Warn,
            LogLevel::Error,
            LogLevel::Info,
            LogLevel::Debug,
        ] {
            let rule = FilterRule::Level(level);
            let json = serde_json::to_string(&rule).expect("ser");
            let back: FilterRule = serde_json::from_str(&json).expect("de");
            assert_eq!(back, rule);
        }
    }
}
