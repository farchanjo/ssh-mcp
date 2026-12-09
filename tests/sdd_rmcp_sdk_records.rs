//! Record proofs for feature 002 (rmcp SDK upgrade).
//!
//! Each test reads a committed artifact and asserts the exact fact the
//! matching Gherkin scenario claims, so a regression fails here.

#![allow(
    clippy::unwrap_used,
    reason = "test assertions may use unwrap for brevity"
)]

const MANIFEST: &str = include_str!("../Cargo.toml");
const LOCK: &str = include_str!("../Cargo.lock");
const TOOLCHAIN: &str = include_str!("../rust-toolchain.toml");
const TOOL_ROUTER: &str = include_str!("../src/infra/mcp/tool_router.rs");
const NOTIFIER: &str = concat!(
    include_str!("../src/adapters/notifier/rmcp_peer.rs"),
    include_str!("../src/adapters/notifier/rmcp_notifier.rs")
);
const STRUCTURED: &str = include_str!("../src/infra/mcp/helpers/structured.rs");
const CHANGELOG: &str = include_str!("../CHANGELOG.md");
const MIGRATION: &str = include_str!("../docs/MIGRATION.md");
const THREAT_MODEL: &str = include_str!("../doc/arch/threat-model/threat-model.md");
const SESSION: &str = include_str!("../session.md");
const SPEC: &str = include_str!("../doc/arch/sdd/002-rmcp-sdk-upgrade/spec.md");
const GATES_MAKEFILE: &str = include_str!("../Makefile");
const NEXTEST: &str = include_str!("../.config/nextest.toml");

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

fn minor(version: &str) -> u32 {
    version
        .split('.')
        .nth(1)
        .expect("a major.minor version")
        .parse()
        .expect("a numeric minor")
}

#[test]
fn manifest_and_lock_resolve_rmcp_3_11_or_later() {
    assert!(MANIFEST.contains("rmcp = { version = \"3.11\""));
    for feature in [
        "server",
        "client",
        "macros",
        "schemars",
        "transport-io",
        "transport-async-rw",
        "transport-streamable-http-server",
    ] {
        assert!(
            MANIFEST.contains(&format!("\"{feature}\"")),
            "feature {feature} must stay enabled"
        );
    }
    let rmcp = locked_version("rmcp");
    let major: u32 = rmcp.split('.').next().expect("a major").parse().unwrap();
    assert!(
        major == 3 && minor(&rmcp) >= 11,
        "rmcp must resolve 3.11.0 or later, got {rmcp}"
    );
    assert!(TOOLCHAIN.contains("1.99.1"));
    assert!(MANIFEST.contains("rust-version = \"1.99\""));
}

#[test]
fn lock_has_no_vulnerable_transport_version_and_keeps_the_chrono_warning() {
    let rmcp = locked_version("rmcp");
    assert!(!rmcp.starts_with("1."), "the vulnerable 1.x line is gone");
    assert!(CHANGELOG.contains("RUSTSEC-2026-0462"));
    assert!(CHANGELOG.contains("RUSTSEC-2026-0543"));
    let tm021 = THREAT_MODEL
        .split_once("### TM-021:")
        .expect("TM-021 exists")
        .1;
    assert!(tm021.contains("closed\nRUSTSEC-2026-0462"));
}

#[test]
fn the_three_adapted_error_classes_are_in_the_source() {
    assert!(TOOL_ROUTER.contains("ReadResourceResponse"));
    assert!(TOOL_ROUTER.contains("ReadResourceResult::new"));
    assert!(NOTIFIER.contains("ResourceUpdatedNotificationParam::new"));
    let prompts = include_str!("../src/infra/mcp/prompts.rs");
    for model in ["ContentBlock", "Role", "CallToolResult"] {
        assert!(
            TOOL_ROUTER.contains(model) || STRUCTURED.contains(model) || prompts.contains(model),
            "the 3.x model type {model} must be imported"
        );
    }
}

#[test]
fn the_catalogue_keeps_all_39_tools() {
    let catalogue = include_str!("../docs/tool-catalog.json");
    let markdown = include_str!("../docs/TOOL_CATALOG.md");
    assert_eq!(catalogue.matches("\n      \"name\": \"").count(), 39);
    assert_eq!(markdown.matches("\n## ").count(), 39);
    assert!(catalogue.contains("\"version\": \"8.0.0\""));
}

#[test]
fn the_initialize_result_keeps_its_capabilities_and_identity() {
    assert!(TOOL_ROUTER.contains("EXPERIMENTAL_INLINE_PUSH_KEY"));
    assert!(TOOL_ROUTER.contains("ssh_inline_push"));
    assert!(TOOL_ROUTER.contains("server_capabilities"));
    assert!(TOOL_ROUTER.contains("build_implementation"));
    assert!(TOOL_ROUTER.contains("INSTRUCTIONS_"));
    assert!(TOOL_ROUTER.contains("read_resource"));
    assert!(TOOL_ROUTER.contains("get_prompt"));
}

#[test]
fn no_deprecated_sdk_alias_survives_and_no_lint_is_silenced() {
    assert!(!TOOL_ROUTER.contains("ClientInfo"));
    assert!(!TOOL_ROUTER.contains("ServerInfo"));
    assert!(!TOOL_ROUTER.contains("allow(deprecated)"));
    let lib = include_str!("../src/lib.rs");
    assert!(!lib.contains("deprecated"));
    let dispatcher = include_str!("../src/embed/dispatcher.rs");
    assert!(!dispatcher.contains(".subscribe("));
    assert!(!dispatcher.contains(".unsubscribe("));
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
fn the_no_default_features_build_keeps_the_port_forward_gate() {
    assert!(MANIFEST.contains("default = [\"port_forward\"]"));
    assert!(TOOL_ROUTER.contains("feature = \"port_forward\""));
    assert!(TOOL_ROUTER.contains("forward_router"));
}

#[test]
fn the_push_suites_and_their_tests_still_exist() {
    let smoke = include_str!("../tests/v5_smoke.rs");
    let daemon = include_str!("../tests/v5_daemon_smoke.rs");
    assert!(smoke.contains("fn t_inline_push_handshake_records_capability"));
    assert!(smoke.contains("fn t_inline_push_full_handshake_to_byte_delivery"));
    assert!(daemon.contains("fn t01_daemon_connect_exec_subscribe_drain"));
    assert!(include_str!("../tests/chaos_inline_push.rs").contains("fn "));
    assert!(include_str!("../tests/property_inline_push.rs").contains("proptest!"));
}

#[test]
fn the_five_python_suites_exist() {
    for path in [
        "../scripts/test_http.py",
        "../scripts/test_transfer_progress.py",
        "../scripts/test_v7_rsync_http.py",
        "../scripts/test_v47_subscriptions.py",
        "../scripts/test_v47_idempotency.py",
    ] {
        let suite = match path {
            "../scripts/test_http.py" => include_str!("../scripts/test_http.py"),
            "../scripts/test_transfer_progress.py" => {
                include_str!("../scripts/test_transfer_progress.py")
            }
            "../scripts/test_v7_rsync_http.py" => include_str!("../scripts/test_v7_rsync_http.py"),
            "../scripts/test_v47_subscriptions.py" => {
                include_str!("../scripts/test_v47_subscriptions.py")
            }
            _ => include_str!("../scripts/test_v47_idempotency.py"),
        };
        assert!(!suite.is_empty(), "{path} must not be empty");
        assert!(suite.contains("def test_"), "{path} must keep tests");
    }
}

#[test]
fn the_validate_baseline_is_recorded() {
    let baseline = include_str!("../doc/arch/quality/verification-baseline.md");
    let row = baseline
        .lines()
        .find(|line| line.starts_with("| 002, 003, 004 |"))
        .expect("the feature-002 row");
    assert!(row.contains("| 70 |"));
    assert!(row.contains("`fqcn.relative-super` 46"));
    assert!(row.contains("`branch.else` 8"));
    assert!(row.contains("`pin.ci.unpinned-action` 5"));
    assert!(row.contains("`pin.docker.unpinned-image` 2"));
    assert!(row.contains("one each of the nine rules above"));
    assert!(baseline.contains("may neither add a finding nor waive a rule"));
    assert!(SPEC.contains("the feature-002 row of"));
    assert!(SPEC.contains("`doc/arch/quality/verification-baseline.md` § Validate Baseline"));
    let flat = SPEC.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("no warning"));
}

#[test]
fn changelog_migration_tm021_and_session_record_the_move() {
    assert!(CHANGELOG.contains("`rmcp` moves to 3.11"));
    assert!(MIGRATION.contains("The MCP SDK moved to `rmcp` 3.11"));
    let tm021 = THREAT_MODEL
        .split_once("### TM-021:")
        .expect("TM-021 exists")
        .1;
    assert!(tm021.contains("the `rmcp` move to 3.11 closed"));
    assert!(SESSION.contains("`rmcp` 1.8.0 to 3.11.0"));
    assert!(SESSION.contains("the set resolves `rmcp 3.11.0`"));
}

#[test]
fn no_newer_protocol_surface_is_implemented() {
    assert!(!TOOL_ROUTER.contains("subscriptions/listen"));
    assert!(!TOOL_ROUTER.contains("2026-07-28"));
    assert!(!TOOL_ROUTER.contains("TaskSupport"));
    assert!(!TOOL_ROUTER.contains("Elicitation"));
}
