//! Markdown + structured renderers for the serial transport (v5.2; ADR 0009).

use crate::adapters::serial::state::SerialPortState;
use crate::infra::mcp::render::connection::append_count_pairs;
use crate::infra::mcp::serial_open_entry::SerialOpenEntry;
use crate::infra::mcp::serial_open_result::SerialOpenResult;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Closed device-family set, in render order.
const DEVICE_FAMILIES: [&str; 6] = ["ttyUSB", "ttyACM", "ttyS", "cu", "COM", "other"];

/// Successor line shared by the non-empty serial summaries.
const NEXT_SCAN: &str =
    "serial_open path=<PORT> baud_rate=115200 | serial_active (already-open ports)";
/// Successor line shared by the non-empty serial-active summaries.
const NEXT_ACTIVE: &str = "sub_open uri=serial://<SERIAL_ID>/output | serial_write serial_id=<SERIAL_ID> | serial_close serial_id=<SERIAL_ID>";

/// Append a `NEXT:` advisory.
fn next_line(out: &mut String, hint: &str) {
    out.push_str("\nNEXT: ");
    out.push_str(hint);
}

/// Append a `HINT:` advisory.
fn hint_line(out: &mut String, body: &str) {
    out.push_str("\nHINT: ");
    out.push_str(body);
}

/// Render the body of a successful `serial_open`.
#[must_use]
pub fn serial_open_render(result: &SerialOpenResult) -> String {
    let mut out = String::with_capacity(384);
    out.push_str("SERIAL_OPEN: OK\nSERIAL_ID: ");
    out.push_str(&result.serial_id);
    out.push_str("\nPATH: ");
    out.push_str(&result.path);
    out.push_str("\nBAUD: ");
    out.push_str(&result.baud_rate.to_string());
    out.push_str("\nFRAMING: ");
    out.push_str(&result.data_bits.to_string());
    out.push_str(&result.parity[..1].to_uppercase());
    out.push_str(&result.stop_bits);
    out.push_str("\nFLOW: ");
    out.push_str(&result.flow_control);
    out.push_str("\nURI: ");
    out.push_str(&result.uri);
    hint_line(
        &mut out,
        &format!(
            "RECOMMENDED: sub_open uri={} for push (debounce + 64 KiB byte-threshold flush; same pipeline as shell:// / command://). Read deltas via resources/read?cursor=auto. Do NOT poll.",
            result.uri
        ),
    );
    next_line(
        &mut out,
        &format!(
            "sub_open uri={} | serial_write serial_id={} | serial_press serial_id={} | serial_close serial_id={}",
            result.uri, result.serial_id, result.serial_id, result.serial_id
        ),
    );
    out
}

/// Build the structured JSON for `serial_open`.
#[must_use]
pub fn serial_open_structured(result: &SerialOpenResult) -> Value {
    json!({
        "tool":         result.tool,
        "status":       result.status,
        "serial_id":    result.serial_id,
        "path":         result.path,
        "baud_rate":    result.baud_rate,
        "data_bits":    result.data_bits,
        "stop_bits":    result.stop_bits,
        "parity":       result.parity,
        "flow_control": result.flow_control,
        "uri":          result.uri,
        "next": [
            format!("sub_open uri={}", result.uri),
            "serial_write".to_string(),
            "serial_press".to_string(),
            "serial_close".to_string(),
        ],
    })
}

/// Render `serial_close`.
#[must_use]
pub fn serial_close_render(serial_id: &str, closed: bool) -> String {
    let mut out = String::with_capacity(160);
    out.push_str("SERIAL_CLOSE: ");
    out.push_str(if closed { "OK" } else { "NOOP" });
    out.push_str("\nSERIAL_ID: ");
    out.push_str(serial_id);
    next_line(
        &mut out,
        "serial_active (audit live ports) | serial_scan (discover devices) | serial_open path=...",
    );
    out
}

/// Render `serial_write`.
#[must_use]
pub fn serial_write_render(serial_id: &str, bytes_sent: usize) -> String {
    let mut out = String::with_capacity(192);
    out.push_str("SERIAL_WRITE: OK\nSERIAL_ID: ");
    out.push_str(serial_id);
    out.push_str("\nBYTES_SENT: ");
    out.push_str(&bytes_sent.to_string());
    hint_line(
        &mut out,
        &format!(
            "RECOMMENDED: response arrives via push on serial://{serial_id}/output. Wait for notifications/resources/updated, then drain with resources/read?cursor=auto."
        ),
    );
    next_line(
        &mut out,
        &format!(
            "sub_open uri=serial://{serial_id}/output | resources/read serial://{serial_id}/output?cursor=auto | serial_press serial_id={serial_id}"
        ),
    );
    out
}

/// Render `serial_press`.
#[must_use]
pub fn serial_send_key_render(
    serial_id: &str,
    key: &str,
    repeat: u32,
    bytes_sent: usize,
) -> String {
    let mut out = String::with_capacity(256);
    out.push_str("SERIAL_PRESS: OK\nSERIAL_ID: ");
    out.push_str(serial_id);
    out.push_str("\nKEY: ");
    out.push_str(key);
    out.push_str("\nREPEAT: ");
    out.push_str(&repeat.to_string());
    out.push_str("\nBYTES_SENT: ");
    out.push_str(&bytes_sent.to_string());
    hint_line(
        &mut out,
        &format!(
            "RECOMMENDED: response arrives via push on serial://{serial_id}/output. Wait for notifications/resources/updated, then drain with resources/read?cursor=auto."
        ),
    );
    next_line(
        &mut out,
        &format!(
            "sub_open uri=serial://{serial_id}/output | resources/read serial://{serial_id}/output?cursor=auto | serial_write serial_id={serial_id}"
        ),
    );
    out
}

/// Render `serial_scan`.
#[must_use]
pub fn serial_list_ports_render(paths: &[String]) -> String {
    let mut out = String::with_capacity(96 + paths.len() * 32);
    out.push_str("SERIAL_SCAN: OK\nTOTAL: ");
    out.push_str(&paths.len().to_string());
    for p in paths {
        out.push_str("\nPORT: ");
        out.push_str(p);
    }
    if !paths.is_empty() {
        next_line(
            &mut out,
            "serial_open path=<PORT> baud_rate=115200 | serial_active (already-open ports)",
        );
    }
    out
}

/// Render `serial_active`.
#[must_use]
pub fn serial_list_open_render(entries: &[SerialOpenEntry]) -> String {
    let mut out = String::with_capacity(160 + entries.len() * 64);
    out.push_str("SERIAL_ACTIVE: OK\nTOTAL: ");
    out.push_str(&entries.len().to_string());
    for e in entries {
        out.push_str("\nSERIAL_ID: ");
        out.push_str(&e.serial_id);
        out.push_str(" PATH=");
        out.push_str(&e.path);
        out.push_str(" BAUD=");
        out.push_str(&e.baud_rate.to_string());
        if let Some(label) = &e.label {
            out.push_str(" LABEL=");
            out.push_str(label);
        }
    }
    if !entries.is_empty() {
        next_line(
            &mut out,
            "sub_open uri=serial://<SERIAL_ID>/output | serial_write serial_id=<SERIAL_ID> | serial_close serial_id=<SERIAL_ID>",
        );
    }
    out
}

/// Derive the device family from a path. The checks run most-specific
/// first; a path outside the known families counts as `other`.
fn device_family(path: &str) -> &'static str {
    let name = path.rsplit('/').next().unwrap_or(path);
    if path.contains("ttyUSB") {
        "ttyUSB"
    } else if path.contains("ttyACM") {
        "ttyACM"
    } else if path.contains("ttyS") {
        "ttyS"
    } else if name.starts_with("cu.") || name == "cu" || name.starts_with("tty.") {
        // macOS exposes the dial-in twin (`tty.usbserial-*`, `tty.usbmodem*`)
        // beside the callout side; both belong to the callout family.
        "cu"
    } else if is_com_name(name) {
        "COM"
    } else {
        "other"
    }
}

/// `COM<n>` device name, Windows style.
fn is_com_name(name: &str) -> bool {
    let Some(digits) = name.strip_prefix("COM") else {
        return false;
    };
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

fn device_counts(paths: &[String]) -> BTreeMap<&'static str, usize> {
    let mut counts: BTreeMap<&'static str, usize> =
        DEVICE_FAMILIES.iter().map(|family| (*family, 0)).collect();
    for path in paths {
        *counts.entry(device_family(path)).or_insert(0) += 1;
    }
    counts
}

fn serial_counts(entries: &[SerialOpenEntry]) -> (BTreeMap<u32, usize>, BTreeMap<String, usize>) {
    let mut by_baud: BTreeMap<u32, usize> = BTreeMap::new();
    let mut by_label: BTreeMap<String, usize> = BTreeMap::new();
    for entry in entries {
        *by_baud.entry(entry.baud_rate).or_insert(0) += 1;
        let label = entry.label.as_deref().unwrap_or("(unlabelled)");
        *by_label.entry(label.to_string()).or_insert(0) += 1;
    }
    (by_baud, by_label)
}

/// Render a grouped `serial_scan` summary: `TOTAL`, the closed
/// `BY_DEVICE` line (every family, zero included) and, when non-empty,
/// the successor line.
#[must_use]
pub fn serial_list_ports_summary_render(paths: &[String]) -> String {
    let counts = device_counts(paths);
    let mut out = String::with_capacity(192);
    out.push_str("SERIAL_SCAN: OK\nTOTAL: ");
    out.push_str(&paths.len().to_string());
    out.push_str("\nBY_DEVICE:");
    for family in DEVICE_FAMILIES {
        out.push(' ');
        out.push_str(family);
        out.push('=');
        out.push_str(&counts.get(family).copied().unwrap_or(0).to_string());
    }
    if !paths.is_empty() {
        next_line(&mut out, NEXT_SCAN);
    }
    out
}

/// Render a grouped `serial_active` summary: `TOTAL`, `BY_BAUD`,
/// `BY_LABEL` and, when non-empty, the successor line.
#[must_use]
pub fn serial_list_open_summary_render(entries: &[SerialOpenEntry]) -> String {
    let (by_baud, by_label) = serial_counts(entries);
    let mut out = String::with_capacity(192);
    out.push_str("SERIAL_ACTIVE: OK\nTOTAL: ");
    out.push_str(&entries.len().to_string());
    append_count_pairs(&mut out, "\nBY_BAUD:", &by_baud);
    append_count_pairs(&mut out, "\nBY_LABEL:", &by_label);
    if !entries.is_empty() {
        next_line(&mut out, NEXT_ACTIVE);
    }
    out
}

/// Build the grouped structured twin for [`serial_list_ports_summary_render`].
#[must_use]
pub fn serial_list_ports_summary_json(paths: &[String]) -> Value {
    let counts = device_counts(paths);
    let mut by_device = serde_json::Map::new();
    for family in DEVICE_FAMILIES {
        by_device.insert(
            family.to_string(),
            Value::from(counts.get(family).copied().unwrap_or(0)),
        );
    }
    json!({
        "tool":   "serial_scan",
        "status": "ok",
        "paths":  [],
        "total":  paths.len(),
        "counts": { "by_device": Value::Object(by_device) },
        "summary": true,
    })
}

/// Build the grouped structured twin for [`serial_list_open_summary_render`].
#[must_use]
pub fn serial_list_open_summary_json(entries: &[SerialOpenEntry]) -> Value {
    let (by_baud, by_label) = serial_counts(entries);
    json!({
        "tool":   "serial_active",
        "status": "ok",
        "ports":  [],
        "total":  entries.len(),
        "counts": { "by_baud": by_baud, "by_label": by_label },
        "summary": true,
    })
}

/// Snapshot a [`SerialPortState`] into the wire-level entry shape.
#[must_use]
pub fn entry_from_state(state: &SerialPortState) -> SerialOpenEntry {
    SerialOpenEntry {
        serial_id: state.id.as_str().to_string(),
        path: state.config.path.clone(),
        baud_rate: state.config.baud_rate,
        label: state.config.label.clone(),
        uri: state.uri(),
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "tests use unwrap/expect for brevity per the repo test policy"
)]
mod tests {
    use super::{
        serial_list_open_summary_json, serial_list_open_summary_render,
        serial_list_ports_summary_json, serial_list_ports_summary_render,
    };
    use crate::infra::mcp::serial_open_entry::SerialOpenEntry;

    fn entry(serial_id: &str, baud_rate: u32, label: Option<&str>) -> SerialOpenEntry {
        SerialOpenEntry {
            serial_id: serial_id.to_string(),
            path: format!("/dev/ttyUSB{serial_id}"),
            baud_rate,
            label: label.map(str::to_string),
            uri: format!("serial://{serial_id}/output"),
        }
    }

    #[test]
    fn serial_scan_summary_groups_device_family() {
        let paths: Vec<String> = [
            "/dev/ttyUSB0",
            "/dev/ttyUSB1",
            "/dev/ttyACM0",
            "/dev/ttyS0",
            "/dev/cu.usbserial-1",
            "/dev/tty.usbserial-1410",
            "/dev/tty.usbmodem14101",
            "COM3",
            "/dev/random",
        ]
        .iter()
        .map(|path| (*path).to_string())
        .collect();
        let body = serial_list_ports_summary_render(&paths);
        assert!(
            body.contains("\nBY_DEVICE: ttyUSB=2 ttyACM=1 ttyS=1 cu=3 COM=1 other=1\n"),
            "{body}"
        );
        assert_eq!(serial_list_ports_summary_json(&paths)["total"], 9);
        assert!(
            !body.contains("\nPORT: "),
            "summary must omit entries: {body}"
        );
        let json = serial_list_ports_summary_json(&paths);
        assert_eq!(json["total"], 9);
        assert_eq!(json["summary"], true);
        assert_eq!(json["paths"].as_array().map(Vec::len), Some(0));
        let by_device = &json["counts"]["by_device"];
        let sum: usize = ["ttyUSB", "ttyACM", "ttyS", "cu", "COM", "other"]
            .iter()
            .filter_map(|family| by_device.get(*family).and_then(serde_json::Value::as_u64))
            .map(|n| usize::try_from(n).unwrap_or(0))
            .sum();
        assert_eq!(sum, 9);
    }

    #[test]
    fn serial_scan_maps_macos_dial_in_names_to_cu() {
        for path in ["/dev/tty.usbserial-1410", "/dev/tty.usbmodem14101"] {
            assert_eq!(super::device_family(path), "cu", "{path}");
        }
        for (path, family) in [
            ("/dev/ttyS0", "ttyS"),
            ("/dev/ttyUSB0", "ttyUSB"),
            ("/dev/ttyACM0", "ttyACM"),
            ("/dev/ttyAMA0", "other"),
            ("COM4", "COM"),
        ] {
            assert_eq!(super::device_family(path), family, "{path}");
        }
    }

    #[test]
    fn serial_scan_summary_empty_repository_omits_next() {
        let body = serial_list_ports_summary_render(&[]);
        assert_eq!(
            body,
            "SERIAL_SCAN: OK\nTOTAL: 0\nBY_DEVICE: ttyUSB=0 ttyACM=0 ttyS=0 cu=0 COM=0 other=0"
        );
    }

    #[test]
    fn serial_active_summary_groups_baud_and_label() {
        let entries = vec![
            entry("a", 9_600, None),
            entry("b", 9_600, Some("gps")),
            entry("c", 115_200, Some("gps")),
        ];
        let body = serial_list_open_summary_render(&entries);
        assert!(body.contains("\nBY_BAUD: 9600=2 115200=1\n"), "{body}");
        assert!(
            body.contains("\nBY_LABEL: (unlabelled)=1 gps=2\n"),
            "{body}"
        );
        assert!(
            !body.contains("\nSERIAL_ID: "),
            "summary omits entries: {body}"
        );
        let json = serial_list_open_summary_json(&entries);
        assert_eq!(json["total"], 3);
        assert_eq!(json["summary"], true);
        assert_eq!(json["counts"]["by_baud"]["9600"], 2);
    }

    #[test]
    fn serial_active_summary_empty_repository_omits_next() {
        let body = serial_list_open_summary_render(&[]);
        assert_eq!(body, "SERIAL_ACTIVE: OK\nTOTAL: 0\nBY_BAUD:\nBY_LABEL:");
    }
}
