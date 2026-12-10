//! Integration tests for `anchorwatch mcp` stdio JSON-RPC 2.0 server
//! and `anchorwatch mcp-config`.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_anchorwatch"))
}

#[test]
fn mcp_config_prints_client_snips_and_refuses_unknown() {
    for client in ["claude-code", "codex", "cursor", "gemini"] {
        let out = Command::new(bin())
            .args(["mcp-config", client])
            .output()
            .unwrap();
        assert!(out.status.success(), "client {client} failed");
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("\"mcpServers\""));
        assert!(text.contains("\"anchorwatch\""));
    }
    let bad = Command::new(bin())
        .args(["mcp-config", "unknown-client"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
}

#[test]
fn mcp_stdio_initialize_lists_five_read_only_tools_and_calls_them() {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let bundle = repo_root.join("examples/bundle");
    let defs = repo_root.join("examples/drift/manifest.json");
    let live = repo_root.join("examples/drift/live-drifted.json");

    let req3 = format!(
        r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"upkeep_dry_run","arguments":{{"bundle":"{}","as_of":"2026-11-24T00:00:00Z"}}}}}}"#,
        bundle.to_str().unwrap()
    );
    let req4 = format!(
        r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{{"name":"check_drift","arguments":{{"definitions_path":"{}","live_path":"{}","as_of":"2026-11-24T00:00:00Z"}}}}}}"#,
        defs.to_str().unwrap(),
        live.to_str().unwrap()
    );
    let req5 = format!(
        r#"{{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{{"name":"inspect_bundle","arguments":{{"bundle":"{}"}}}}}}"#,
        bundle.to_str().unwrap()
    );
    let requests = format!(
        "{}\n{}\n{}\n{req3}\n{req4}\n{req5}\n{}\n",
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"test","version":"0.1.0"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"explain_reason","arguments":{"code":"STALE"}}}"#,
    );

    let mut child = Command::new(bin())
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(requests.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 6, "expected 6 responses, got:\n{stdout}");
    assert!(lines[0].contains("\"protocolVersion\":\"2025-03-26\""));
    assert!(lines[1].contains("\"readOnlyHint\":true"));
    assert!(lines[1].contains("upkeep_dry_run"));
    assert!(lines[1].contains("inspect_queue"));
    assert!(lines[2].contains("SUPERSESSION DEFECT"));
    assert!(lines[3].contains("AW-DRF-01"));
    assert!(lines[4].contains("concept_count"));
    assert!(lines[5].contains("stale_after"));
}
