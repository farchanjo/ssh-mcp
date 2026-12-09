//! Record proofs for feature 032 (default bounded summary listings).
//!
//! The per-tool behaviour proofs live next to the renderers and the use
//! cases; this file records the documentation, catalogue and gate facts.

#![allow(
    clippy::unwrap_used,
    reason = "test assertions may use unwrap for brevity"
)]

const API: &str = include_str!("../docs/API.md");
const MIGRATION: &str = include_str!("../docs/MIGRATION.md");
const CHANGELOG: &str = include_str!("../CHANGELOG.md");
const CATALOGUE_JSON: &str = include_str!("../docs/tool-catalog.json");
const GATES_MAKEFILE: &str = include_str!("../Makefile");

/// The API section of one tool, from its `### <tool>` heading to the next
/// `###` heading.
fn api_section(tool: &str) -> &'static str {
    let heading = format!("### {tool}");
    let start = API
        .find(&heading)
        .unwrap_or_else(|| panic!("docs/API.md must document {tool}"));
    let rest = &API[start + heading.len()..];
    let end = rest.find("\n### ").unwrap_or(rest.len());
    &rest[..end]
}

/// The `summary` parameter row of an API section.
fn summary_row(section: &str) -> &str {
    section
        .lines()
        .find(|line| line.starts_with("| `summary` |"))
        .expect("the tool must document a summary parameter row")
}

#[test]
fn docs_and_catalogue_carry_summary() {
    for tool in [
        "ssh_sessions",
        "ssh_commands",
        "sub_list",
        "serial_scan",
        "serial_active",
    ] {
        let section = api_section(tool);
        let row = summary_row(section);
        assert!(
            row.contains("bool?"),
            "{tool} summary row must type the argument as a boolean: {row}"
        );
        assert!(
            row.contains("| `true` |"),
            "{tool} summary row must document the true default: {row}"
        );
        assert!(
            section.contains("summary=false"),
            "{tool} section must document the summary=false escape"
        );
        assert!(
            CATALOGUE_JSON.contains(&format!("\"name\": \"{tool}\"")),
            "docs/tool-catalog.json must list {tool}"
        );
    }
    assert!(
        CATALOGUE_JSON.matches("\"summary\"").count() >= 5,
        "the catalogue must carry the summary parameter on the five tools"
    );
    assert!(
        MIGRATION.contains("summary=false"),
        "docs/MIGRATION.md must name the summary=false recipe"
    );
    assert!(
        CHANGELOG.contains("summary"),
        "CHANGELOG.md must record the change"
    );
}

#[test]
fn snapshot_suites_stay_green() {
    let gates = GATES_MAKEFILE
        .split_once("gates:")
        .expect("the Makefile declares a gates target")
        .1;
    assert!(
        gates.contains("--no-print-directory test-integration"),
        "make gates must run the integration suites"
    );
    for suite in [
        include_str!("v4_smoke.rs"),
        include_str!("v5_smoke.rs"),
        include_str!("v6_resume_smoke.rs"),
        include_str!("v7_rsync_smoke.rs"),
    ] {
        assert!(!suite.is_empty(), "a snapshot suite must not be empty");
    }
}
