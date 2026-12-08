//! Record proofs for feature 005 (subscription pause delivery).
//!
//! The delivery proofs are async tests in the adapter and use-case modules;
//! this file records the gate and documentation facts.

#![allow(
    clippy::unwrap_used,
    reason = "test assertions may use unwrap for brevity"
)]

const API: &str = include_str!("../docs/API.md");
const OPERATIONS: &str = include_str!("../docs/OPERATIONS.md");
const ARCHITECTURE: &str = include_str!("../docs/ARCHITECTURE.md");
const MIGRATION: &str = include_str!("../docs/MIGRATION.md");
const CHANGELOG: &str = include_str!("../CHANGELOG.md");
const SESSION: &str = include_str!("../session.md");
const FUNCTIONAL: &str = include_str!("../doc/arch/functional/functional.md");
const RUNBOOK: &str = include_str!("../doc/arch/runbooks/incident-push-delivery-lost.md");
const SPEC: &str = include_str!("../doc/arch/sdd/005-subscription-pause-delivery/spec.md");
const GATES_MAKEFILE: &str = include_str!("../Makefile");
const NEXTEST: &str = include_str!("../.config/nextest.toml");

fn occurrences(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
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
fn catalogue_files_are_not_touched_by_the_feature() {
    let catalogue = include_str!("../docs/tool-catalog.json");
    assert_eq!(catalogue.matches("\n      \"name\": \"").count(), 39);
    assert!(catalogue.contains("sub_pause"));
    assert!(catalogue.contains("sub_resume"));
    assert!(!catalogue.contains("STATE: paused"));
}

#[test]
fn the_pause_and_resume_sentences_read_the_new_way() {
    assert!(API.contains("Suspend delivery for the lane."));
    assert!(API.contains("Resume delivery after `sub_pause` and emit one catch-up"));
    assert!(OPERATIONS.contains("suspended delivery for that lane"));
    assert!(OPERATIONS.contains("delivery for that lane is paused"));
    assert!(ARCHITECTURE.contains("suspend delivery without disconnecting"));
    assert_eq!(occurrences(API, "drain loop"), 0);
    assert_eq!(occurrences(OPERATIONS, "drain loop"), 0);
}

#[test]
fn the_historical_release_note_stays_as_written() {
    assert!(MIGRATION.contains("Suspend the lane's drain loop."));
    assert!(MIGRATION.contains("Resume the drain loop."));
    let adr = include_str!("../docs/adr/0004-channel-mux-fairness.md");
    assert!(adr.contains("consumer task suspends until resume"));
    assert!(adr.contains("Resume drain."));
}

#[test]
fn api_names_sub_open_as_the_gated_path_and_the_inline_gap() {
    let pause = API
        .split_once("### sub_pause")
        .expect("the sub_pause section")
        .1;
    assert!(pause.contains("Gates the lanes opened by `sub_open`"));
    assert!(pause.contains("`resources/subscribe` opens no lane"));
    let resume = API
        .split_once("### sub_resume")
        .expect("the sub_resume section")
        .1;
    assert!(resume.contains("read the gap with `resources/read?cursor=<last cursor_after>`"));
}

#[test]
fn changelog_migration_and_session_carry_the_record() {
    assert!(CHANGELOG.contains("`sub_pause`"));
    assert!(MIGRATION.contains("sub_pause"));
    assert!(SESSION.contains("resources/subscribe"));
    assert!(FUNCTIONAL.contains("`resources/subscribe` path uses the registry only"));
    assert!(RUNBOOK.contains("sub_resume"));
}

#[test]
fn the_residual_defect_entry_exists() {
    assert!(SESSION.contains("resources/subscribe"));
    let defects = SESSION
        .split_once("### Defects verified in the code during the session")
        .expect("the defect heading")
        .1;
    assert!(defects.contains("resources/subscribe"));
}

#[test]
fn the_validate_baseline_is_recorded() {
    let baseline = include_str!("../doc/arch/quality/verification-baseline.md");
    let row = baseline
        .lines()
        .find(|line| line.starts_with("| 005, 006, 007 |"))
        .expect("the feature-005 row");
    assert!(row.contains("| 68 |"));
    assert!(row.contains("the 70-error set with `branch.else` at 6"));
    assert!(row.contains("`llm-context.regeneration.drift`"));
    let origin = baseline
        .lines()
        .find(|line| line.starts_with("| 002, 003, 004 |"))
        .expect("the 70-error set");
    assert!(origin.contains("`fqcn.relative-super` 46"));
    assert!(origin.contains("`pin.ci.unpinned-action` 5"));
    assert!(origin.contains("`pin.docker.unpinned-image` 2"));
    assert!(baseline.contains("may neither add a finding nor waive a rule"));
    assert!(SPEC.contains("row 005 of"));
    assert!(SPEC.contains("doc/arch/quality/verification-baseline.md"));
    assert!(SPEC.contains("§ Validate"));
    let flat = SPEC.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("no warning"));
}

#[test]
fn the_gate_reference_counts_are_recorded() {
    let baseline = include_str!("../doc/arch/quality/verification-baseline.md");
    let row = baseline
        .lines()
        .find(|line| line.starts_with("| 005 |") && line.contains("2315"))
        .expect("the feature-005 floor row");
    assert!(row.contains("| 2141 | 2315 |"));
    assert!(baseline.contains("no `#[allow]`\nand no `#[expect]` is added"));
    assert!(SPEC.contains("the feature-005 floors (2141 lib, 2315 integration"));
    assert!(SPEC.contains("`doc/arch/quality/verification-baseline.md` § Gate Floors"));
    assert!(SPEC.contains("No lint is\ndisabled, no `#[allow]` or `#[expect]` is added"));
}
