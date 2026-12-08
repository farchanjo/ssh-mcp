//! Record proofs for feature 007 (sub_open resource check).
//!
//! The refusal proofs are async tests; this file records the shared-policy,
//! document, gate and session facts.

#![allow(
    clippy::unwrap_used,
    reason = "test assertions may use unwrap for brevity"
)]

const GUARD: &str = include_str!("../src/application/resource_guard.rs");
const SUBSCRIBE: &str = include_str!("../src/application/subscribe_resource.rs");
const SUBSCRIBE_ADMIN: &str = include_str!("../src/application/subscription_admin/subscribe.rs");
const API: &str = include_str!("../docs/API.md");
const OPERATIONS: &str = include_str!("../docs/OPERATIONS.md");
const LLM_GUIDE: &str = include_str!("../docs/LLM_GUIDE.md");
const RESOURCES: &str = include_str!("../docs/RESOURCES.md");
const CHANGELOG: &str = include_str!("../CHANGELOG.md");
const MIGRATION: &str = include_str!("../docs/MIGRATION.md");
const FUNCTIONAL: &str = include_str!("../doc/arch/functional/functional.md");
const RUNBOOK: &str = include_str!("../doc/arch/runbooks/incident-push-delivery-lost.md");
const SESSION: &str = include_str!("../session.md");
const SPEC: &str = include_str!("../doc/arch/sdd/007-sub-open-resource-check/spec.md");
const GATES_MAKEFILE: &str = include_str!("../Makefile");

fn occurrences(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

#[test]
fn the_kind_policy_exists_once_and_both_use_cases_call_it() {
    assert_eq!(
        occurrences(SUBSCRIBE, "ResourceKind::Forward | ResourceKind::Serial"),
        1
    );
    assert!(SUBSCRIBE.contains("pub(crate) async fn ensure_exists"));
    assert!(GUARD.contains("ensure_exists("));
    assert!(SUBSCRIBE_ADMIN.contains("guard_resource"));
    assert!(SUBSCRIBE_ADMIN.contains(".ensure(kind, id)"));
}

#[test]
fn the_policy_checks_the_four_repository_kinds_and_spares_three() {
    assert!(SUBSCRIBE.contains("ResourceKind::Shell => ensure_shell"));
    assert!(SUBSCRIBE.contains("ResourceKind::Command => ensure_command"));
    assert!(SUBSCRIBE.contains("ResourceKind::Transfer => ensure_transfer"));
    assert!(SUBSCRIBE.contains("ResourceKind::Session => ensure_session"));
    assert!(
        SUBSCRIBE.contains(
            "ResourceKind::Forward | ResourceKind::Serial | ResourceKind::Rsync => Ok(())"
        )
    );
}

#[test]
fn api_documents_the_per_kind_code() {
    assert!(API.contains(
        "`SHELL_NOT_FOUND`, `COMMAND_NOT_FOUND`, `TRANSFER_NOT_FOUND`, `SESSION_NOT_FOUND`"
    ));
    assert!(API.contains("A missing `shell`, `command`, `transfer` or `session` id is refused"));
    assert!(API.contains(
        "`forward`, `serial` and `rsync` attach before the producer and are not checked"
    ));
    assert!(!API.contains("LANE_LIMIT"));
}

#[test]
fn operations_separates_sub_open_from_resources_subscribe() {
    let section = OPERATIONS
        .split_once("### 4. `resources/subscribe` returns `RESOURCE_GONE`")
        .expect("the RESOURCE_GONE section")
        .1;
    assert!(section.contains("`sub_open` never returns `RESOURCE_GONE`"));
    assert!(section.contains(
        "a resource whose lifecycle is `Closed` while its repository row still exists is accepted"
    ));
    assert!(section.contains(
        "SHELL_NOT_FOUND` / `COMMAND_NOT_FOUND` / `TRANSFER_NOT_FOUND` / `SESSION_NOT_FOUND`"
    ));
}

#[test]
fn the_agent_guides_state_the_per_kind_code() {
    assert!(LLM_GUIDE.contains("`sub_open` does not return `RESOURCE_GONE`"));
    assert!(
        LLM_GUIDE
            .contains("A `ssh_shell_*` or `sub_open` call referenced a closed or unknown shell")
    );
    assert!(
        RESOURCES.contains(
            "`sub_open` refuses a missing `shell`, `command`, `transfer` or `session` id"
        )
    );
    assert!(
        RESOURCES.contains(
            "`forward`, `serial` and `rsync` may be opened before the producer publishes"
        )
    );
}

#[test]
fn changelog_migration_functional_and_runbook_record_the_guard() {
    assert!(CHANGELOG.contains("**`sub_open` refuses a missing repository-backed resource.**"));
    assert!(MIGRATION.contains("**A missing id is refused before any lane.**"));
    assert!(
        FUNCTIONAL.contains(
            "`sub_open` refuses a missing `shell`, `command`, `transfer` or `session` id"
        )
    );
    assert!(RUNBOOK.contains("the call is refused with the per-kind"));
}

#[test]
fn session_records_the_out_of_scope_defects() {
    let defects = SESSION
        .split_once("### Defects verified in the code during the session")
        .expect("the defect heading")
        .1;
    assert!(defects.contains("sub_open"));
    assert!(defects.contains("op sends its `sub_id` string as the `resources/unsubscribe` URI"));
    assert!(defects.contains("BYTES"));
    assert!(defects.contains("FILTER_INVALID"));
    assert!(defects.contains("not in the tree"));
    assert!(SESSION.contains("trace layer"));
}

#[test]
fn the_catalogue_keeps_the_frozen_description() {
    let catalogue = include_str!("../docs/TOOL_CATALOG.md");
    assert!(catalogue.contains("RESOURCE_NOT_FOUND"));
}

#[test]
fn the_validate_baseline_is_recorded() {
    let baseline = include_str!("../doc/arch/quality/verification-baseline.md");
    let row = baseline
        .lines()
        .find(|line| line.starts_with("| 005, 006, 007 |"))
        .expect("the feature-007 row");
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
    assert!(SPEC.contains("the feature-007 row of"));
    assert!(SPEC.contains("`doc/arch/quality/verification-baseline.md` § Validate Baseline"));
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
