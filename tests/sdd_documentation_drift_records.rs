//! Record proofs for feature 004 (documentation drift corrections).
//!
//! Each test reads a committed document and asserts the exact corrected
//! statement the matching Gherkin scenario claims.

#![allow(
    clippy::unwrap_used,
    reason = "test assertions may use unwrap for brevity"
)]

const MIGRATION: &str = include_str!("../docs/MIGRATION.md");
const OPERATIONS: &str = include_str!("../docs/OPERATIONS.md");
const CONFIGURATION: &str = include_str!("../docs/CONFIGURATION.md");
const API: &str = include_str!("../docs/API.md");
const DAEMON: &str = include_str!("../docs/DAEMON.md");
const THREAT_MODEL: &str = include_str!("../doc/arch/threat-model/threat-model.md");
const SESSION: &str = include_str!("../session.md");
const SPEC: &str = include_str!("../doc/arch/sdd/004-documentation-drift-corrections/spec.md");
const ADR: &str = include_str!("../doc/arch/adr/0004-documentation-drift-corrections.md");
const FEATURE: &str =
    include_str!("../doc/arch/specs/features/documentation-drift-corrections.feature");

fn occurrences(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

#[test]
fn the_upgrade_guide_says_a_stale_lock_resolves_by_itself() {
    assert!(!MIGRATION.contains("cargo update -p russh -p russh-sftp"));
    assert!(MIGRATION.contains("needs no manual step"));
    assert!(occurrences(MIGRATION, "needs no manual step") >= 2);
    assert!(MIGRATION.contains("cargo re-resolves it on the next invocation"));
}

#[test]
fn internal_error_documents_the_lane_caps() {
    assert_eq!(occurrences(OPERATIONS, "currently never raised"), 0);
    assert_eq!(occurrences(OPERATIONS, "17th"), 0);
    let line = OPERATIONS
        .lines()
        .find(|line| line.starts_with("- `INTERNAL_ERROR`"))
        .expect("the INTERNAL_ERROR bullet");
    assert!(line.contains("`SSH_MAX_SUBS_PER_URI`"));
    assert!(line.contains("`SSH_MAX_SUBS_TOTAL`"));
    assert!(line.contains("max subs per URI exceeded"));
}

#[test]
fn the_cap_codes_are_the_emitted_ones() {
    assert_eq!(occurrences(CONFIGURATION, "LANE_LIMIT_PER_URI"), 0);
    assert_eq!(occurrences(CONFIGURATION, "LANE_LIMIT_TOTAL"), 0);
    assert!(CONFIGURATION.contains("Returns `MAX_SUBS_PER_URI_EXCEEDED` once exhausted."));
    assert!(CONFIGURATION.contains("Returns `MAX_SUBS_TOTAL_EXCEEDED` once exhausted."));
}

#[test]
fn the_filter_compile_failure_is_invalid_argument_everywhere_but_the_configuration_promise() {
    let corpus = format!("{API}\n{THREAT_MODEL}\n{CONFIGURATION}");
    assert_eq!(occurrences(&corpus, "FILTER_INVALID"), 1);
    assert!(CONFIGURATION.contains("Returns `FILTER_INVALID` past the cap."));
    assert!(API.contains("`INVALID_ARGUMENT` (regex compile)"));
    assert!(THREAT_MODEL.contains("no production caller applies"));
    assert!(THREAT_MODEL.contains("`INVALID_ARGUMENT`"));
}

#[test]
fn the_sub_open_error_list_names_only_emitted_codes() {
    let errors = API
        .lines()
        .find(|line| line.contains("`MAX_SUBS_PER_URI_EXCEEDED`"))
        .expect("the sub_open error list");
    for code in [
        "MAX_SUBS_PER_URI_EXCEEDED",
        "MAX_SUBS_TOTAL_EXCEEDED",
        "INVALID_ARGUMENT",
        "SHELL_NOT_FOUND",
        "COMMAND_NOT_FOUND",
        "TRANSFER_NOT_FOUND",
        "SESSION_NOT_FOUND",
    ] {
        assert!(errors.contains(code), "the list must name {code}");
    }
    for retired in [
        "LANE_LIMIT_PER_URI",
        "LANE_LIMIT_TOTAL",
        "FILTER_INVALID",
        "INLINE_PUSH_BAD_PARAMS",
    ] {
        assert!(!API.contains(retired), "the list must not name {retired}");
    }
}

#[test]
fn the_daemon_subscribe_op_reports_subscribe_failed() {
    let line = DAEMON
        .lines()
        .find(|line| line.starts_with("Errors: `SUBSCRIBE_FAILED`"))
        .expect("the subscribe error line");
    assert!(line.contains("carried in `detail`"));
    assert!(line.contains("`resources/subscribe`"));
}

#[test]
fn the_seven_named_documents_and_session_carry_the_corrections() {
    for (name, document) in [
        ("MIGRATION.md", MIGRATION),
        ("OPERATIONS.md", OPERATIONS),
        ("CONFIGURATION.md", CONFIGURATION),
        ("API.md", API),
        ("DAEMON.md", DAEMON),
        ("threat-model.md", THREAT_MODEL),
        ("session.md", SESSION),
    ] {
        assert!(!document.is_empty(), "{name} must exist");
    }
    assert!(SESSION.contains("SSH_FILTER_REGEX_MAX"));
}

#[test]
fn the_validate_baseline_is_recorded() {
    let baseline = include_str!("../doc/arch/quality/verification-baseline.md");
    let row = baseline
        .lines()
        .find(|line| line.starts_with("| 002, 003, 004 |"))
        .expect("the feature-004 row");
    assert!(row.contains("| 70 |"));
    assert!(row.contains("`fqcn.relative-super` 46"));
    assert!(row.contains("`branch.else` 8"));
    assert!(row.contains("`pin.ci.unpinned-action` 5"));
    assert!(row.contains("`pin.docker.unpinned-image` 2"));
    assert!(row.contains("one each of the nine rules above"));
    assert!(baseline.contains("may neither add a finding nor waive a rule"));
    assert!(SPEC.contains("the feature-004 row of"));
    assert!(SPEC.contains("`doc/arch/quality/verification-baseline.md` § Validate Baseline"));
    let flat = SPEC.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("no warning"));
}

#[test]
fn session_records_the_three_defects_and_the_open_item() {
    assert!(occurrences(SESSION, "SSH_FILTER_REGEX_MAX") >= 1);
    assert!(occurrences(SESSION, "lag_policy") >= 1);
    assert!(occurrences(SESSION, "INVALID_LIFETIME") >= 1);
    assert!(occurrences(SESSION, "sub_filter") >= 1);
    let defects = SESSION
        .split_once("### Defects verified in the code during the session")
        .expect("the defect heading")
        .1;
    assert!(defects.contains("SSH_FILTER_REGEX_MAX"));
    assert!(defects.contains("INVALID_LIFETIME"));
    let open_items = SESSION
        .split_once("### Open items for the owner")
        .expect("the owner heading")
        .1;
    assert!(open_items.contains("sub_filter"));
}

#[test]
fn the_provenance_sentence_appears_in_each_artifact() {
    assert!(occurrences(SPEC, "owner's instruction to carry") >= 1);
    assert_eq!(occurrences(ADR, "owner's instruction to carry"), 1);
    assert_eq!(occurrences(FEATURE, "owner's instruction to carry"), 1);
}
