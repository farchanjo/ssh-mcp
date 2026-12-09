//! Record proofs for feature 009 (subscription stability and producer
//! buffers).
//!
//! The behaviour proofs are async tests in the adapter and use-case modules,
//! plus the allocation and loom suites; this file records the wire, gate and
//! corpus facts.

#![allow(
    clippy::unwrap_used,
    reason = "test assertions may use unwrap for brevity"
)]

const SESSION: &str = include_str!("../session.md");
const OBSERVABILITY: &str = include_str!("../doc/arch/observability/observability.md");
const SPEC: &str = include_str!(
    "../doc/arch/sdd/009-subscription-stability-and-producer-buffers-pace-and-dirty/spec.md"
);
const GATES_MAKEFILE: &str = include_str!("../Makefile");
const CONFIGURATION: &str = include_str!("../docs/CONFIGURATION.md");

fn occurrences(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

#[test]
fn the_catalogue_is_unchanged() {
    let catalogue = include_str!("../docs/tool-catalog.json");
    let markdown = include_str!("../docs/TOOL_CATALOG.md");
    assert_eq!(catalogue.matches("\n      \"name\": \"").count(), 39);
    assert_eq!(markdown.matches("\n## ").count(), 39);
    assert!(catalogue.contains("\"version\": \"8.0.0\""));
}

#[test]
fn gate_runs_four_commands() {
    let gates = GATES_MAKEFILE
        .split_once("gates:")
        .expect("the Makefile declares a gates target")
        .1;
    for command in ["fmt", "lint-dev", "test", "test-integration"] {
        assert!(gates.contains(&format!("--no-print-directory {command}")));
    }
}

#[test]
fn the_validate_result_is_recorded() {
    assert!(SPEC.contains("`speckit validate` exits 0 with zero errors and zero\nwarnings."));
}

#[test]
fn session_records_the_repaired_defects() {
    for marker in [
        "A1 — the force-flush tick broadcasts with no dirty state",
        "A5 — nothing stops the task when the resource ends",
        "D3 — `peer_progress` is never removed",
    ] {
        assert!(SESSION.contains(marker), "session.md must record {marker}");
    }
    assert!(occurrences(SESSION, "Repaired") >= 3);
}

#[test]
fn observability_records_the_resource_end_bound() {
    assert!(OBSERVABILITY.contains("removed when the resource ends"));
    assert!(OBSERVABILITY.contains("do not accumulate across open/end cycles"));
}

#[test]
fn the_read_cap_defaults_are_recorded() {
    assert!(CONFIGURATION.contains("| `SSH_RESOURCE_READ_MAX_BYTES` |"));
    assert!(CONFIGURATION.contains("`65_536`"));
    assert!(
        CONFIGURATION.contains("`SSH_NOTIFY_FLUSH_NOW_MIN_MS`")
            || CONFIGURATION.contains("FLUSH_NOW")
    );
}
