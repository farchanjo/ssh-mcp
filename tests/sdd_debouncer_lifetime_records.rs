//! Record proofs for feature 008 (debouncer consumer lifetime).
//!
//! The lifetime proofs are async tests in the registry and composition
//! modules; this file records the gate, wire and session facts.

#![allow(
    clippy::unwrap_used,
    reason = "test assertions may use unwrap for brevity"
)]

const REGISTRY: &str = include_str!("../src/adapters/subscription/memory_registry.rs");
const SESSION: &str = include_str!("../session.md");
const SPEC: &str = include_str!("../doc/arch/sdd/008-debouncer-consumer-lifetime/spec.md");
const GATES_MAKEFILE: &str = include_str!("../Makefile");
const NEXTEST: &str = include_str!("../.config/nextest.toml");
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
    assert!(catalogue.contains("\"version\": \"7.2.0\""));
}

#[test]
fn gate_runs_four_commands_with_no_retries() {
    let gates = GATES_MAKEFILE
        .split_once("gates:")
        .expect("the Makefile declares a gates target")
        .1;
    for command in ["fmt", "lint-dev", "test", "test-integration"] {
        assert!(gates.contains(&format!("--no-print-directory {command}")));
    }
    let default_profile = NEXTEST
        .split_once("[profile.default]")
        .expect("a default profile")
        .1;
    assert!(default_profile.contains("retries = 0"));
}

#[test]
fn the_validate_baseline_is_recorded() {
    let baseline = include_str!("../doc/arch/quality/verification-baseline.md");
    let row = baseline
        .lines()
        .find(|line| line.starts_with("| 008 |") && line.contains("| 63 |"))
        .expect("the feature-008 row");
    assert!(row.contains("| 63 |"));
    assert!(row.contains("`fqcn.relative-super` 46"));
    assert!(row.contains("`branch.else` 6"));
    assert!(row.contains("`pin.ci.unpinned-action` 5"));
    assert!(row.contains("`pin.docker.unpinned-image` 2"));
    assert!(row.contains("five landing-hygiene findings"));
    assert!(row.contains("`llms-txt.file.missing`"));
    assert!(row.contains("`ci.gitlab.missing`"));
    assert!(baseline.contains("may neither add a finding nor waive a rule"));
    assert!(SPEC.contains("The feature-008 row of `doc/arch/quality/verification-baseline.md`"));
    assert!(SPEC.contains("§ Validate Baseline records the post-landing baseline"));
    assert!(SPEC.contains("no warning fires"));
}

#[test]
fn session_records_every_measured_defect_with_its_file_line() {
    for marker in [
        "src/adapters/subscription/memory_registry.rs:440-476",
        "src/composition/prod.rs:762-774",
        "src/adapters/ssh/russh_adapter.rs:1498-1527",
        "src/application/rsync_sync.rs:754-778",
        "src/adapters/ssh/russh_adapter.rs:890-897",
        "docs/API.md:1122",
        "src/application/subscription_admin.rs:150-160",
    ] {
        assert!(SESSION.contains(marker), "session.md must cite {marker}");
    }
    let defects = SESSION
        .split_once("### Defects verified in the code during the session")
        .expect("the defect heading")
        .1;
    assert!(occurrences(defects, "/var/tmp/ssh-mcp/end-repro.patch") >= 4);
    assert!(defects.contains("not in the tree"));
}

#[test]
fn the_stop_decision_exists_once() {
    assert_eq!(occurrences(REGISTRY, "fn remove_debouncer"), 1);
    let release = REGISTRY
        .split_once("pub fn release_if_idle_uri")
        .expect("the release function")
        .1;
    assert!(release.contains("self.remove_debouncer(kind, &id, occupied)"));
    assert!(release.contains("consumers_empty(uri, presence.as_deref())"));
}

#[test]
fn the_test_module_keeps_its_reasoned_allow_and_no_ignore() {
    assert!(REGISTRY.contains("#[allow(\n    clippy::unwrap_used,"));
    assert!(REGISTRY.contains("reason = \""));
    assert!(!REGISTRY.contains("#[ignore"));
    assert!(!REGISTRY.contains("#[expect("));
}

#[test]
fn the_lane_caps_keep_their_defaults() {
    assert!(CONFIGURATION.contains("| `SSH_MAX_SUBS_PER_URI` | `u16` | `16` |"));
    assert!(CONFIGURATION.contains("| `SSH_MAX_SUBS_TOTAL` | `u16` | `1024` |"));
}
