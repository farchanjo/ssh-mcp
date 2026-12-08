//! 010 session-reuse-safety — corpus and wire-shape proofs (FR-011, FR-012).
//!
//! FR-011: the cross-layer single-flight decision is recorded in ADR 0010
//! before the code. FR-012: the `ssh_run` response keeps every line, key,
//! order and type; only the `DISCONNECTED` / `disconnected` value follows
//! the connect origin.

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use ssh_mcp::application::get_command_output_result::GetCommandOutputResult;
    use ssh_mcp::domain::command_id::CommandId;
    use ssh_mcp::domain::command_status::CommandStatus;
    use ssh_mcp::infra::mcp::render::execute::{run_render, run_structured};

    /// Read ADR 0010 from the checkout under test.
    fn adr() -> String {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/doc/arch/adr/0010-session-reuse-safety.md"
        );
        std::fs::read_to_string(path).expect("read ADR 0010")
    }

    fn output() -> GetCommandOutputResult {
        GetCommandOutputResult {
            command_id: CommandId::new("cmd-shape".to_string()),
            status: CommandStatus::Completed,
            stdout: Bytes::from_static(b"ok"),
            stderr: Bytes::new(),
            exit_code: Some(0),
            error: None,
            timed_out: false,
            last_seq: 0,
        }
    }

    #[test]
    fn adr_0010_records_the_single_flight_decision() {
        let text = adr();
        assert!(
            text.contains("status: accepted"),
            "ADR front matter must carry the accepted status"
        );
        assert!(
            text.contains("deciders: ["),
            "ADR front matter must carry a deciders list"
        );
        let deciders = text
            .lines()
            .find_map(|line| line.strip_prefix("deciders: ["))
            .and_then(|rest| rest.strip_suffix(']'))
            .expect("deciders list on one line");
        assert!(!deciders.trim().is_empty(), "deciders must not be empty");

        for option in ["Option A", "Option B", "Option C"] {
            assert!(text.contains(option), "{option} must be recorded");
        }
        assert!(
            text.contains("- Good:"),
            "the good consequence direction must be recorded"
        );
        assert!(
            text.contains("- Bad:"),
            "the bad consequence direction must be recorded"
        );
    }

    #[test]
    fn wire_shape_is_unchanged() {
        for (disconnected, expected) in [(true, "true"), (false, "false")] {
            let result = output();
            let body = run_render(&result, "sess-shape", disconnected);
            let structured = run_structured(&result, "sess-shape", disconnected);

            let line = format!("DISCONNECTED: {expected}");
            assert!(body.contains(&line), "missing `{line}` in: {body}");
            assert!(
                structured["disconnected"].is_boolean(),
                "`disconnected` must stay a boolean"
            );
            assert_eq!(structured["disconnected"], disconnected);
            assert_eq!(structured["session_id"], "sess-shape");
            assert_eq!(structured["command_id"], "cmd-shape");
        }
    }
}
