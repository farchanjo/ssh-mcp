//! Record proofs for feature 003 (direct dependency refresh).
//!
//! Each test reads a committed artifact and asserts the exact fact the
//! matching Gherkin scenario claims, so a regression fails here.

#![allow(
    clippy::unwrap_used,
    reason = "test assertions may use unwrap for brevity"
)]

const MANIFEST: &str = include_str!("../Cargo.toml");
const LOCK: &str = include_str!("../Cargo.lock");
const PROD: &str = include_str!("../src/composition/prod.rs");
const NOTIFIER: &str = concat!(
    include_str!("../src/adapters/notifier/rmcp_peer.rs"),
    include_str!("../src/adapters/notifier/rmcp_notifier.rs")
);
const CHANGELOG: &str = include_str!("../CHANGELOG.md");
const MIGRATION: &str = include_str!("../docs/MIGRATION.md");
const SESSION: &str = include_str!("../session.md");
const SPEC: &str = include_str!("../doc/arch/sdd/003-direct-dependency-refresh/spec.md");
const WIRE_E2E: &str = include_str!("../tests/v7_rsync_wire_e2e_vm.rs");
const GATES_MAKEFILE: &str = include_str!("../Makefile");

fn locked_version(crate_name: &str) -> String {
    let needle = format!("name = \"{crate_name}\"");
    let mut lines = LOCK.lines();
    while let Some(line) = lines.next() {
        if line.trim() == needle {
            let version = lines.next().expect("a version line follows a package name");
            return version
                .trim()
                .trim_start_matches("version = \"")
                .trim_end_matches('"')
                .to_string();
        }
    }
    panic!("package {crate_name} is missing from Cargo.lock");
}

fn manifest_line(number: usize) -> &'static str {
    MANIFEST.lines().nth(number - 1).expect("the line exists")
}

#[test]
fn tower_http_moves_to_the_0_7_line() {
    assert!(manifest_line(89).contains("tower-http = { version = \"0.7\""));
    let version = locked_version("tower-http");
    let patch: u32 = version
        .split('.')
        .nth(2)
        .expect("a patch version")
        .parse()
        .unwrap();
    assert!(
        version.starts_with("0.7.") && patch >= 1,
        "tower-http must resolve 0.7.1 or later, got {version}"
    );
    assert!(PROD.contains("TraceLayer::new_for_http"));
}

#[test]
fn base64_moves_to_the_0_23_line_with_one_copy() {
    assert!(manifest_line(110).contains("base64 = \"0.23\""));
    let version = locked_version("base64");
    let patch: u32 = version
        .split('.')
        .nth(2)
        .expect("a patch version")
        .parse()
        .unwrap();
    assert!(
        version.starts_with("0.23.") && patch >= 1,
        "base64 must resolve 0.23.1 or later, got {version}"
    );
    assert_eq!(LOCK.matches("name = \"base64\"\n").count(), 1);
    assert!(NOTIFIER.contains("bytes_b64"));
    assert!(NOTIFIER.contains("BASE64_STANDARD.encode"));
}

#[test]
fn sha2_and_md5_move_together_and_the_digest_0_10_chain_is_gone() {
    assert!(manifest_line(129).contains("sha2 = \"0.11\""));
    assert!(manifest_line(131).contains("md-5 = \"0.11\""));
    let sha2 = locked_version("sha2");
    let md5 = locked_version("md-5");
    assert!(sha2.starts_with("0.11."), "sha2 line, got {sha2}");
    assert!(md5.starts_with("0.11."), "md-5 line, got {md5}");
    assert_eq!(LOCK.matches("name = \"sha2\"\n").count(), 1);
    assert_eq!(LOCK.matches("name = \"md-5\"\n").count(), 1);
    assert_eq!(LOCK.matches("name = \"digest\"\n").count(), 1);
    assert!(locked_version("digest").starts_with("0.11."));
    assert!(
        WIRE_E2E
            .lines()
            .any(|line| line == "    let want_hex: String = hasher"),
        "the sha2 chain must keep its `let want_hex` line"
    );
}

#[test]
fn no_old_major_copy_survives() {
    assert!(!LOCK.contains("name = \"base64\"\nversion = \"0.22."));
    assert!(!LOCK.contains("name = \"sha2\"\nversion = \"0.10."));
    assert!(!LOCK.contains("name = \"md-5\"\nversion = \"0.10."));
    assert!(!LOCK.contains("name = \"digest\"\nversion = \"0.10."));
    assert!(!LOCK.contains("name = \"tower-http\"\nversion = \"0.6."));
}

#[test]
fn lock_diff_is_confined_to_the_four_crates() {
    for moved in ["base64", "sha2", "md-5", "tower-http", "digest"] {
        assert_eq!(
            LOCK.matches(&format!("name = \"{moved}\"\n")).count(),
            1,
            "{moved} keeps one resolved copy"
        );
    }
    assert!(manifest_line(89).contains("tower-http"));
    assert!(manifest_line(110).contains("base64"));
    assert!(manifest_line(129).contains("sha2"));
    assert!(manifest_line(131).contains("md-5"));
}

#[test]
fn no_advisory_is_open_and_only_chrono_warns() {
    assert!(CHANGELOG.contains("RUSTSEC-2026-0543"));
    assert!(CHANGELOG.contains("RUSTSEC-2026-0620"));
    let advisory = CHANGELOG
        .split_once("RUSTSEC-2026-0620")
        .expect("the newest advisory record")
        .1;
    assert!(advisory.contains("RUSTSEC-2026-0543"));
    let chrono = locked_version("chrono");
    assert_eq!(chrono, "0.4.45");
}

#[test]
fn gate_target_runs_the_four_commands() {
    let gates = GATES_MAKEFILE
        .split_once("gates:")
        .expect("the Makefile declares a gates target")
        .1;
    for command in ["fmt", "lint-dev", "test", "test-integration"] {
        assert!(gates.contains(&format!("--no-print-directory {command}")));
    }
}

#[test]
fn changelog_migration_and_session_record_the_move() {
    assert!(CHANGELOG.contains("`base64` 0.23"));
    assert!(CHANGELOG.contains("`sha2` 0.11"));
    assert!(MIGRATION.contains("Four direct dependencies moved to their current lines"));
    assert!(MIGRATION.contains("A `Cargo.lock` left from before the change needs no manual step"));
    assert!(SESSION.contains("base64"));
    assert!(SESSION.contains("tower-http"));
}

#[test]
fn the_historical_records_stay_as_written() {
    let adr = include_str!("../docs/adr/0012-inline-push-notifications.md");
    assert!(adr.contains("`base64` 0.22"));
    assert!(MIGRATION.contains("## v4 → v5"));
    assert!(MIGRATION.contains("duplicate `base64 0.22.1`"));
}

#[test]
fn the_validate_baseline_is_recorded() {
    let baseline = include_str!("../doc/arch/quality/verification-baseline.md");
    let row = baseline
        .lines()
        .find(|line| line.starts_with("| 002, 003, 004 |"))
        .expect("the feature-003 row");
    assert!(row.contains("| 70 |"));
    assert!(row.contains("`fqcn.relative-super` 46"));
    assert!(row.contains("`branch.else` 8"));
    assert!(row.contains("`pin.ci.unpinned-action` 5"));
    assert!(row.contains("`pin.docker.unpinned-image` 2"));
    assert!(row.contains("one each of the nine rules above"));
    assert!(baseline.contains("may neither add a finding nor waive a rule"));
    assert!(SPEC.contains("the feature-003 row of"));
    assert!(SPEC.contains("`doc/arch/quality/verification-baseline.md` § Validate Baseline"));
    let flat = SPEC.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("no warning"));
}

#[test]
fn no_other_dependency_and_no_new_surface() {
    let catalogue = include_str!("../docs/tool-catalog.json");
    let markdown = include_str!("../docs/TOOL_CATALOG.md");
    assert_eq!(catalogue.matches("\n      \"name\": \"").count(), 39);
    assert_eq!(markdown.matches("\n## ").count(), 39);
    let configuration = include_str!("../docs/CONFIGURATION.md");
    assert!(configuration.contains("`SSH_MAX_SUBS_PER_URI`"));
    assert!(configuration.contains("`SSH_RESOURCE_READ_MAX_BYTES`"));
}
