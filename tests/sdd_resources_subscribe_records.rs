//! Record proofs for feature 006 (resources/subscribe lane removal).
//!
//! The behaviour proofs are async tests in the use-case modules; this file
//! records the document, gate and session facts.

#![allow(
    clippy::unwrap_used,
    reason = "test assertions may use unwrap for brevity"
)]

const LLM_GUIDE: &str = include_str!("../docs/LLM_GUIDE.md");
const OPERATIONS: &str = include_str!("../docs/OPERATIONS.md");
const README: &str = include_str!("../README.md");
const API: &str = include_str!("../docs/API.md");
const RESOURCES: &str = include_str!("../docs/RESOURCES.md");
const ARCHITECTURE: &str = include_str!("../docs/ARCHITECTURE.md");
const FUNCTIONAL: &str = include_str!("../doc/arch/functional/functional.md");
const MIGRATION: &str = include_str!("../docs/MIGRATION.md");
const ADR_0004: &str = include_str!("../docs/adr/0004-channel-mux-fairness.md");
const CHANGELOG: &str = include_str!("../CHANGELOG.md");
const SESSION: &str = include_str!("../session.md");
const SPEC: &str = include_str!("../doc/arch/sdd/006-resources-subscribe-lane-removal/spec.md");
const GATES_MAKEFILE: &str = include_str!("../Makefile");

fn occurrences(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

#[test]
fn no_document_gives_the_legacy_method_a_lane_or_a_sub_id() {
    assert!(LLM_GUIDE.contains("A legacy `resources/subscribe` is peer-keyed and owns no lane"));
    assert!(
        LLM_GUIDE
            .contains("A `resources/subscribe` subscription is removed by `resources/unsubscribe`")
    );
    assert!(OPERATIONS.contains("the legacy `resources/subscribe` returns no id"));
    assert!(README.contains("registers a peer-keyed subscription with no lane"));
    assert!(API.contains("`resources/subscribe` opens no lane"));
    assert!(ARCHITECTURE.contains("the legacy method opens no lane"));
    assert!(
        FUNCTIONAL.contains("`resources/subscribe` path uses the registry only and opens no lane")
    );
    assert!(RESOURCES.contains("Server->>Reg: subscribe(kind, id, uri, peer)"));
}

#[test]
fn the_two_historical_passages_stay_as_written() {
    assert!(MIGRATION.contains("`SubId` (UUIDv7 per `resources/subscribe` or `sub_open` call)"));
    assert!(MIGRATION.contains("## v4 → v5"));
    assert!(ADR_0004.contains("Producer keeps emitting; consumer task suspends until resume."));
    assert!(ADR_0004.contains("Resume drain."));
}

#[test]
fn the_snapshot_family_no_longer_shows_a_legacy_lane() {
    assert!(CHANGELOG.contains("`sub_list`, `sub_stats` and `sub_stats_all` show no row for it"));
    assert!(API.contains("`sub_list` / `sub_stats` / `sub_stats_all` are pure reads"));
}

#[test]
fn changelog_and_session_record_the_removal() {
    assert!(CHANGELOG.contains("`resources/subscribe` no longer opens a lane."));
    let entry = SESSION
        .split_once("`src/application/subscribe_resource.rs:133-152`")
        .expect("the legacy-lane defect entry")
        .1;
    assert!(entry.contains("Repaired in feature\n  006"));
    assert!(entry.contains("opens no lane"));
}

#[test]
fn session_records_the_two_out_of_scope_defects_with_their_patch_path() {
    assert!(SESSION.contains("PeerGcUseCase"));
    assert!(SESSION.contains("unsubscribe_sync"));
    assert!(occurrences(SESSION, "/var/tmp/ssh-mcp/resub-repro.patch") >= 2);
    let defects = SESSION
        .split_once("### Defects verified in the code during the session")
        .expect("the defect heading")
        .1;
    assert!(defects.contains("src/application/peer_gc.rs:68-71"));
    assert!(defects.contains("src/adapters/subscription/memory_registry.rs:458-467"));
    assert!(defects.contains("not in the tree"));
}

#[test]
fn the_validate_baseline_is_recorded() {
    let baseline = include_str!("../doc/arch/quality/verification-baseline.md");
    let row = baseline
        .lines()
        .find(|line| line.starts_with("| 005, 006, 007 |"))
        .expect("the feature-006 row");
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
    assert!(SPEC.contains("row 006 of"));
    assert!(SPEC.contains("doc/arch/quality/verification-baseline.md"));
    assert!(SPEC.contains("§ Validate"));
    let flat = SPEC.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("no warning"));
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
fn the_catalogue_keeps_the_empty_result_tools() {
    let catalogue = include_str!("../docs/tool-catalog.json");
    assert_eq!(catalogue.matches("\n      \"name\": \"").count(), 39);
    let handlers = include_str!("../src/infra/mcp/resource_handlers.rs");
    assert!(handlers.contains("async fn subscribe_impl"));
    assert!(handlers.contains("async fn unsubscribe_impl"));
}
