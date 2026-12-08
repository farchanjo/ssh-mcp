//! Record proofs for feature 001 (russh advisory upgrade).
//!
//! Each test reads a committed artifact and asserts the exact fact the
//! matching Gherkin scenario claims, so a regression fails here.

#![allow(
    clippy::unwrap_used,
    reason = "test assertions may use unwrap for brevity"
)]

const MANIFEST: &str = include_str!("../Cargo.toml");
const LOCK: &str = include_str!("../Cargo.lock");
const SESSION: &str = include_str!("../src/adapters/ssh/internal/session.rs");
const SFTP: &str = include_str!("../src/adapters/sftp/internal/sftp.rs");
const RSYNC_FS: &str = include_str!("../src/adapters/sftp/rsync_fs_impl.rs");
const CHANGELOG: &str = include_str!("../CHANGELOG.md");
const MIGRATION: &str = include_str!("../docs/MIGRATION.md");
const THREAT_MODEL: &str = include_str!("../doc/arch/threat-model/threat-model.md");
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

fn occurrences(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

#[test]
fn cargo_manifest_pins_russh_0_65_and_russh_sftp_4() {
    assert!(MANIFEST.contains("russh = \"0.65\""));
    assert!(MANIFEST.contains("russh-sftp = \"4\""));
    assert!(!MANIFEST.contains("russh = \"0.60\""));
    assert!(!MANIFEST.contains("russh-sftp = \"2\""));
}

#[test]
fn lock_resolves_russh_0_65_x_and_russh_sftp_4_x() {
    let russh = locked_version("russh");
    let russh_sftp = locked_version("russh-sftp");
    assert!(
        russh.starts_with("0.65."),
        "russh must stay on the 0.65 line, got {russh}"
    );
    assert!(
        russh_sftp.starts_with("4."),
        "russh-sftp must stay on the 4 line, got {russh_sftp}"
    );
}

#[test]
fn lock_carries_no_advisory_version_on_the_ssh_transport() {
    assert!(locked_version("rsa").starts_with("0.10."));
    assert!(locked_version("crypto-bigint").starts_with("0.7."));
    let rsa = locked_version("rsa");
    let crypto_bigint = locked_version("crypto-bigint");
    assert!(!rsa.contains("-rc."), "the rsa release candidate is gone");
    assert!(
        !crypto_bigint.contains("-rc."),
        "the crypto-bigint release candidate is gone"
    );
    assert!(!LOCK.contains("name = \"russh\"\nversion = \"0.60."));
    assert!(LOCK.contains("name = \"chrono\""));
    assert!(CHANGELOG.contains("RUSTSEC-2026-0543"));
}

#[test]
fn check_server_key_takes_the_certificate_variant_and_rejects_it() {
    assert!(SESSION.contains("server_public_key: &keys::PublicKeyOrCertificate"));
    assert!(SESSION.contains("keys::PublicKeyOrCertificate::Certificate(_)"));
    assert!(SESSION.contains("no certificate validation"));
}

#[test]
fn gate_target_runs_the_four_verified_change_commands() {
    let gates = GATES_MAKEFILE
        .split_once("gates:")
        .expect("the Makefile declares a gates target")
        .1;
    for command in ["fmt", "lint-dev", "test", "test-integration"] {
        assert!(
            gates.contains(&format!("--no-print-directory {command}")),
            "gates must run {command}"
        );
    }
    assert!(!GATES_MAKEFILE.contains("--retries"));
}

#[test]
fn the_three_python_suites_exist_and_are_requires_sshd_gated() {
    let http = include_str!("../scripts/test_http.py");
    let transfer = include_str!("../scripts/test_transfer_progress.py");
    let rsync = include_str!("../scripts/test_v7_rsync_http.py");
    assert!(http.contains("requires_sshd"));
    assert!(transfer.contains("requires_sshd"));
    assert!(rsync.contains("requires_sshd"));
}

#[test]
fn changelog_migration_and_tm021_record_the_move() {
    assert!(CHANGELOG.contains("`russh` moves to 0.65"));
    assert!(CHANGELOG.contains("`russh-sftp` on 4"));
    assert!(MIGRATION.contains("requires `russh` 0.65 and `russh-sftp` 4"));
    assert!(MIGRATION.contains("RUSTSEC-2026-0492"));
    let tm021 = THREAT_MODEL
        .split_once("### TM-021:")
        .expect("TM-021 exists")
        .1;
    assert!(tm021.contains("`russh` half of the cure"));
    assert!(tm021.contains("RUSTSEC-2026-0543"));
    assert!(tm021.contains("`russh 0.65.4`"));
    assert!(tm021.contains("`russh-sftp 4.0.0`"));
}

#[test]
fn sftp_adapter_uses_file_level_writes_only() {
    assert!(!SFTP.contains("session.write("));
    assert!(!SFTP.contains("sftp.write("));
    assert!(SFTP.contains("file.write_all("));
    assert!(RSYNC_FS.contains("file.write_all("));
    assert!(SFTP.contains("SftpSession::new("));
    for call in [
        "metadata(",
        "create(",
        "open_with_flags(",
        "read_dir(",
        "symlink_metadata(",
        "read_link(",
        "create_dir(",
        "remove_dir(",
        "remove_file(",
        "symlink(",
        "set_metadata(",
        "close(",
    ] {
        assert!(
            SFTP.contains(call) || RSYNC_FS.contains(call),
            "the adapter must keep the session-level {call} call"
        );
    }
}

#[test]
fn the_environment_variable_table_keeps_its_names() {
    let configuration = include_str!("../docs/CONFIGURATION.md");
    assert!(configuration.contains("`SSH_MCP_PEER_GC_INTERVAL_S`"));
    assert!(configuration.contains("`SSH_MAX_SUBS_PER_URI`"));
    assert!(configuration.contains("`SSH_MAX_SUBS_TOTAL`"));
    assert!(occurrences(&configuration, "| `SSH_") > 20);
}
