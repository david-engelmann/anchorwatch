//! Zero-dependency JSON-RPC 2.0 stdio MCP server exposing strictly
//! read-only inspection tools for OKF v0.3 bundles, re-verification
//! queues, and semantic-layer drift checks.

use std::io::{BufRead, Write};
use std::path::Path;

use anchorwatch_core::CONTRACT_VERSION;
use anchorwatch_core::bundle::Bundle;
use anchorwatch_core::drift::{StubDriftAuditor, run_drift_check};
use anchorwatch_core::json::{Json, Parsed, parse};
use anchorwatch_core::perishables::PerishablesAuditor;
use anchorwatch_core::queue::{
    ATTESTATION_DEFECT, DEFINITION_DRIFT, INDEX_DRIFT, LAPSED_VERIFICATION, MALFORMED_VERIFICATION,
    NO_REVIEW_DATE, PROVENANCE_GAP, REGISTRY_DRIFT, STALE, SUPERSESSION_DEFECT, TIER_DROP,
    TYPE_MISSING, inspect_queue_file,
};
use anchorwatch_core::upkeep::{Mode, run_pass};

const PROTOCOL_VERSION: &str = "2025-03-26";

pub fn run_mcp_stdio() -> Result<(), String> {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| format!("stdin read error: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(response) = handle_json_line(trimmed) {
            writeln!(out, "{response}").map_err(|e| format!("stdout write error: {e}"))?;
            out.flush()
                .map_err(|e| format!("stdout flush error: {e}"))?;
        }
    }
    Ok(())
}

pub fn handle_json_line(line: &str) -> Option<String> {
    let Some(req) = parse(line) else {
        return Some(compact_json(&rpc_error(
            None,
            -32700,
            "Parse error: invalid JSON",
        )));
    };
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
    if method.starts_with("notifications/") || id.is_none() {
        return None;
    }
    let params = req.get("params");
    let resp = match method {
        "initialize" => {
            let result = Json::obj(vec![
                (
                    "capabilities",
                    Json::obj(vec![("tools", Json::obj(vec![]))]),
                ),
                ("protocolVersion", Json::Str(PROTOCOL_VERSION.to_string())),
                (
                    "serverInfo",
                    Json::obj(vec![
                        ("name", Json::Str("anchorwatch".to_string())),
                        ("version", Json::Str(env!("CARGO_PKG_VERSION").to_string())),
                    ]),
                ),
            ]);
            rpc_ok(id, result)
        }
        "ping" => rpc_ok(id, Json::obj(vec![])),
        "tools/list" => rpc_ok(id, tools_list_payload()),
        "tools/call" => {
            let name = params
                .and_then(|p| p.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let args = params.and_then(|p| p.get("arguments"));
            match call_tool(name, args) {
                Ok(text) => rpc_ok(
                    id,
                    Json::obj(vec![
                        (
                            "content",
                            Json::Arr(vec![Json::obj(vec![
                                ("text", Json::Str(text)),
                                ("type", Json::Str("text".to_string())),
                            ])]),
                        ),
                        ("isError", Json::Bool(false)),
                    ]),
                ),
                Err(msg) => rpc_ok(
                    id,
                    Json::obj(vec![
                        (
                            "content",
                            Json::Arr(vec![Json::obj(vec![
                                ("text", Json::Str(msg)),
                                ("type", Json::Str("text".to_string())),
                            ])]),
                        ),
                        ("isError", Json::Bool(true)),
                    ]),
                ),
            }
        }
        other => rpc_error(id, -32601, &format!("Method not found: {other}")),
    };
    Some(compact_json(&resp))
}

fn compact_json(val: &Json) -> String {
    let rendered = val.render();
    let mut out = String::with_capacity(rendered.len());
    let mut in_str = false;
    let mut escaped = false;
    for ch in rendered.chars() {
        if in_str {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
        } else if ch == '"' {
            in_str = true;
            out.push(ch);
        } else if !ch.is_ascii_whitespace() {
            out.push(ch);
        }
    }
    out
}

fn parsed_to_json(v: &Parsed) -> Json {
    match v {
        Parsed::Null => Json::Str("null".to_string()),
        Parsed::Bool(b) => Json::Bool(*b),
        Parsed::Num(n) => {
            if let Ok(i) = n.parse::<i64>() {
                Json::Int(i)
            } else {
                Json::Str(n.clone())
            }
        }
        Parsed::Str(s) => Json::Str(s.clone()),
        Parsed::Arr(items) => Json::Arr(items.iter().map(parsed_to_json).collect()),
        Parsed::Obj(map) => Json::Obj(
            map.iter()
                .map(|(k, v)| (k.clone(), parsed_to_json(v)))
                .collect(),
        ),
    }
}

fn rpc_ok(id: Option<Parsed>, result: Json) -> Json {
    let id_json = id.as_ref().map(parsed_to_json).unwrap_or(Json::Int(0));
    Json::obj(vec![
        ("id", id_json),
        ("jsonrpc", Json::Str("2.0".to_string())),
        ("result", result),
    ])
}

fn rpc_error(id: Option<Parsed>, code: i64, message: &str) -> Json {
    let id_json = id.as_ref().map(parsed_to_json).unwrap_or(Json::Int(0));
    Json::obj(vec![
        (
            "error",
            Json::obj(vec![
                ("code", Json::Int(code)),
                ("message", Json::Str(message.to_string())),
            ]),
        ),
        ("id", id_json),
        ("jsonrpc", Json::Str("2.0".to_string())),
    ])
}

fn read_only_annotations() -> Json {
    Json::obj(vec![
        ("destructiveHint", Json::Bool(false)),
        ("idempotentHint", Json::Bool(true)),
        ("openWorldHint", Json::Bool(false)),
        ("readOnlyHint", Json::Bool(true)),
    ])
}

fn tool_schema(name: &str, description: &str, props: Vec<(&str, Json)>, required: &[&str]) -> Json {
    Json::obj(vec![
        ("annotations", read_only_annotations()),
        ("description", Json::Str(description.to_string())),
        (
            "inputSchema",
            Json::obj(vec![
                ("properties", Json::obj(props)),
                (
                    "required",
                    Json::Arr(
                        required
                            .iter()
                            .map(|s| Json::Str((*s).to_string()))
                            .collect(),
                    ),
                ),
                ("type", Json::Str("object".to_string())),
            ]),
        ),
        ("name", Json::Str(name.to_string())),
    ])
}

fn str_prop(desc: &str) -> Json {
    Json::obj(vec![
        ("description", Json::Str(desc.to_string())),
        ("type", Json::Str("string".to_string())),
    ])
}

fn tools_list_payload() -> Json {
    let tools = vec![
        tool_schema(
            "upkeep_dry_run",
            "Run a read-only dry-run upkeep pass over an OKF v0.3 bundle at a pinned RFC 3339 instant without mutating files or spawning interpreters.",
            vec![
                ("bundle", str_prop("Path to the OKF v0.3 bundle directory.")),
                (
                    "as_of",
                    str_prop("Pinned RFC 3339 timestamp (e.g. 2026-11-24T00:00:00Z)."),
                ),
                ("format", str_prop("Output format: json (default) or md.")),
            ],
            &["bundle", "as_of"],
        ),
        tool_schema(
            "check_drift",
            "Compare an exported semantic layer definition (dbt, Snowflake, Databricks, Genie, Ossie, or Neo4j OGS) against an exported live schema JSON without warehouse credentials.",
            vec![
                (
                    "definitions_path",
                    str_prop("Path to the exported definition snapshot."),
                ),
                (
                    "live_path",
                    str_prop("Path to the exported live schema JSON."),
                ),
                (
                    "state_dir",
                    str_prop(
                        "Optional existing drift state directory to read previous queue history from.",
                    ),
                ),
                ("as_of", str_prop("Pinned RFC 3339 timestamp.")),
                ("format", str_prop("Output format: json (default) or md.")),
            ],
            &["definitions_path", "live_path", "as_of"],
        ),
        tool_schema(
            "inspect_bundle",
            "Inspect an OKF bundle inventory: snapshot hash, concept count, types, review dates, and declared okf_version.",
            vec![("bundle", str_prop("Path to the OKF bundle directory."))],
            &["bundle"],
        ),
        tool_schema(
            "inspect_queue",
            "Read the versioned re-verification or drift queue JSON from a bundle root, state directory, or queue file.",
            vec![
                (
                    "path",
                    str_prop("Bundle root, state directory, or queue JSON path."),
                ),
                ("format", str_prop("Output format: json (default) or md.")),
            ],
            &["path"],
        ),
        tool_schema(
            "explain_reason",
            "Explain any anchorwatch queue reason code or semantic drift rule id (triggers, severity, and safe remediation).",
            vec![(
                "code",
                str_prop("Queue reason code (e.g. STALE) or drift rule id (e.g. AW-DRF-02)."),
            )],
            &["code"],
        ),
    ];
    Json::obj(vec![("tools", Json::Arr(tools))])
}

fn arg_str<'a>(args: Option<&'a Parsed>, key: &str) -> Option<&'a str> {
    args.and_then(|a| a.get(key)).and_then(|v| v.as_str())
}

fn call_tool(name: &str, args: Option<&Parsed>) -> Result<String, String> {
    match name {
        "upkeep_dry_run" => {
            let bundle = arg_str(args, "bundle").ok_or("missing required argument 'bundle'")?;
            let as_of = arg_str(args, "as_of").ok_or("missing required argument 'as_of'")?;
            let format = arg_str(args, "format").unwrap_or("json");
            let auditor = PerishablesAuditor {
                execute_attestations: false,
            };
            let report = run_pass(Path::new(bundle), as_of, &auditor, Mode::DryRun)?;
            match format {
                "md" => Ok(report.to_markdown()),
                _ => Ok(report.to_json()),
            }
        }
        "check_drift" => {
            let defs = arg_str(args, "definitions_path")
                .ok_or("missing required argument 'definitions_path'")?;
            let live = arg_str(args, "live_path").ok_or("missing required argument 'live_path'")?;
            let as_of = arg_str(args, "as_of").ok_or("missing required argument 'as_of'")?;
            let state_dir = arg_str(args, "state_dir").unwrap_or("");
            let format = arg_str(args, "format").unwrap_or("json");
            let state_path = if state_dir.is_empty() {
                Path::new("__nonexistent_read_only_state__")
            } else {
                Path::new(state_dir)
            };
            let report = run_drift_check(
                Path::new(defs),
                Path::new(live),
                state_path,
                as_of,
                &StubDriftAuditor,
                Mode::DryRun,
            )?;
            match format {
                "md" => Ok(report.to_markdown()),
                _ => Ok(report.to_json()),
            }
        }
        "inspect_bundle" => {
            let bundle_path =
                arg_str(args, "bundle").ok_or("missing required argument 'bundle'")?;
            let bundle = Bundle::load(Path::new(bundle_path))?;
            let concepts: Vec<Json> = bundle
                .concepts()
                .map(|c| {
                    Json::obj(vec![
                        (
                            "concept_id",
                            Json::Str(
                                c.relpath
                                    .strip_suffix(".md")
                                    .unwrap_or(&c.relpath)
                                    .to_string(),
                            ),
                        ),
                        ("hash", Json::Str(c.hash.clone())),
                        ("relpath", Json::Str(c.relpath.clone())),
                        (
                            "stale_after",
                            Json::Str(c.frontmatter.stale_after.clone().unwrap_or_default()),
                        ),
                        (
                            "status",
                            Json::Str(
                                c.frontmatter
                                    .status
                                    .clone()
                                    .unwrap_or_else(|| "stable".to_string()),
                            ),
                        ),
                        (
                            "type",
                            Json::Str(c.frontmatter.concept_type.clone().unwrap_or_default()),
                        ),
                    ])
                })
                .collect();
            let okf_version = bundle
                .file("index.md")
                .and_then(|f| f.frontmatter.okf_version.clone())
                .unwrap_or_default();
            Ok(Json::obj(vec![
                ("concept_count", Json::Int(concepts.len() as i64)),
                ("concepts", Json::Arr(concepts)),
                ("contract", Json::Str(CONTRACT_VERSION.to_string())),
                ("file_count", Json::Int(bundle.files.len() as i64)),
                ("okf_version", Json::Str(okf_version)),
                ("snapshot_hash", Json::Str(bundle.snapshot_hash())),
            ])
            .render())
        }
        "inspect_queue" => {
            let path = arg_str(args, "path").ok_or("missing required argument 'path'")?;
            let as_md = arg_str(args, "format") == Some("md");
            inspect_queue_file(Path::new(path), as_md)
        }
        "explain_reason" => {
            let code = arg_str(args, "code").ok_or("missing required argument 'code'")?;
            Ok(explain_code_json(code))
        }
        other => Err(format!("unknown tool: {other}")),
    }
}

fn explain_code_json(code: &str) -> String {
    let norm = code.trim().to_ascii_uppercase().replace('_', " ");
    let (summary, remediation) = match norm.as_str() {
        STALE => (
            "The concept's stale_after review date has passed at the pinned as-of instant (or is unparseable).",
            "A reviewer (person or agent) should re-verify the concept and update stale_after and verified[].",
        ),
        LAPSED_VERIFICATION => (
            "Previously current verification events now predate the concept's generated.at timestamp.",
            "Re-verify the updated content and record a new verified[] event at or after generated.at.",
        ),
        TIER_DROP => (
            "Recomputed trust tier is strictly lower than the previous pass's recorded tier (human-reviewed drops sort at priority 0).",
            "Investigate why current verifications lapsed or became malformed and restore verification.",
        ),
        MALFORMED_VERIFICATION => (
            "A verified[] entry is missing an actor (`by`) or a parseable RFC 3339 timestamp (`at`).",
            "Fix the malformed verified[] entry so the auditor can evaluate it honestly.",
        ),
        ATTESTATION_DEFECT => (
            "Under --attest, an Attested Computation's recomputed output differs from claimed_result or cannot be attested.",
            "Reconcile the computation script, parameters, or claimed_result in the concept.",
        ),
        SUPERSESSION_DEFECT => (
            "A superseded_by link points to a missing target, forms a cycle, or sits on a concept not marked status: deprecated.",
            "Point superseded_by at an existing concept, break cycles, or set status: deprecated.",
        ),
        PROVENANCE_GAP => (
            "An in-bundle source file is missing, its SHA-256 hash drifted, or a footnote citation has no matching source id.",
            "Restore the referenced source, refresh its recorded hash after review, or add the missing sources entry.",
        ),
        NO_REVIEW_DATE => (
            "The concept carries no stale_after review date at all.",
            "Assign an explicit stale_after date; anchorwatch never invents review dates on its own.",
        ),
        TYPE_MISSING => (
            "A concept tracked in .recension/state.json lost its required frontmatter `type` key.",
            "Run upkeep with --apply to restore `type` from the manifest (if frontmatter block remains) or restore frontmatter manually.",
        ),
        INDEX_DRIFT => (
            "A directory index.md link set disagrees with the concepts currently in that directory.",
            "Run upkeep with --apply to regenerate prose-free indexes, or update hand-written prose indexes manually.",
        ),
        DEFINITION_DRIFT => (
            "A semantic layer definition references a relation, column, or type that diverged from the live warehouse schema export.",
            "Update the semantic layer definition (using the rename candidate when AW-DRF-02 fires) or reconcile the warehouse migration.",
        ),
        REGISTRY_DRIFT => (
            "A generated claim registry references a missing concept, a dangling supersession edge, or duplicate claim ids.",
            "Regenerate the claim registry from the current bundle state.",
        ),
        "AW-DRF-01" => (
            "Referenced relation or column is absent from the live schema with no unique rename candidate.",
            "Check whether the table/column was dropped or renamed without a clear match.",
        ),
        "AW-DRF-02" => (
            "Referenced column is absent and exactly one normalized rename candidate exists in the live table.",
            "Review the suggested candidate column name and update the semantic definition.",
        ),
        "AW-DRF-03" => (
            "Column exists in the live schema, but its declared type family differs from the live type family.",
            "Update the declared column type or cast in the semantic definition.",
        ),
        _ => (
            "Unknown reason code or drift rule identifier.",
            "Use one of the 12 queue reasons (STALE, LAPSED VERIFICATION, TIER DROP, MALFORMED VERIFICATION, ATTESTATION DEFECT, SUPERSESSION DEFECT, PROVENANCE GAP, NO REVIEW DATE, TYPE MISSING, INDEX DRIFT, DEFINITION DRIFT, REGISTRY DRIFT) or AW-DRF-01..03.",
        ),
    };
    Json::obj(vec![
        ("code", Json::Str(code.trim().to_string())),
        ("remediation", Json::Str(remediation.to_string())),
        ("summary", Json::Str(summary.to_string())),
    ])
    .render()
}

pub fn mcp_config_json(client: &str) -> Result<String, String> {
    match client {
        "claude-code" | "codex" | "cursor" | "gemini" => Ok(Json::obj(vec![(
            "mcpServers",
            Json::obj(vec![(
                "anchorwatch",
                Json::obj(vec![
                    ("args", Json::strings(&["mcp".to_string()])),
                    ("command", Json::Str("anchorwatch".to_string())),
                ]),
            )]),
        )])
        .render()),
        other => Err(format!(
            "unknown mcp-config client: {other} (known: claude-code, codex, cursor, gemini)"
        )),
    }
}
