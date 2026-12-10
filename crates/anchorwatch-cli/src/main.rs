//! The anchorwatch command line entry point.
//!
//! Subcommands:
//! - `upkeep`: runs one upkeep pass over an OKF v0.3 bundle at a pinned as-of instant.
//! - `drift`: compares exported semantic layer definitions against an exported live schema.
//! - `migrate`: converts a knowledge tree into an OKF v0.3 bundle under a source profile.
//! - `queue`: prints the versioned machine-readable queue JSON (or Markdown) to stdout.
//! - `completions`: prints shell completion scripts.
//! - `mcp` / `mcp-config`: starts the read-only stdio MCP server or prints client config.
//!
//! Upkeep runs against the perishables trust auditor; drift compares exported snapshots
//! through the drift auditor contract. Upkeep and drift are dry runs unless `--apply` is
//! given, and every report names the auditor it ran against.

mod mcp;

use std::path::PathBuf;
use std::process::ExitCode;

use anchorwatch_core::auditor::Severity;
use anchorwatch_core::drift::{DriftReport, StubDriftAuditor, run_drift_check};
use anchorwatch_core::json::Json;
use anchorwatch_core::migrate::{
    ClaudeMemoryProfile, LinearDocsProfile, NotionProfile, OkfNativeProfile, Profile,
    RepoDocsProfile, run_migration,
};
use anchorwatch_core::perishables::PerishablesAuditor;
use anchorwatch_core::queue::{QueueItem, inspect_queue_file};
use anchorwatch_core::upkeep::{Mode, PassReport, run_pass};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputFormat {
    Json,
    Md,
    Sarif,
    Github,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FailOn {
    Error,
    Warning,
    Any,
}

fn exit_error() -> ExitCode {
    ExitCode::from(2)
}

fn exit_gate_failed() -> ExitCode {
    ExitCode::from(1)
}

fn print_root_help() {
    println!(
        "anchorwatch {} (contract {})

Deterministic upkeep engine for OKF v0.3 knowledge bundles and semantic layer drift checks.

USAGE:
  anchorwatch <COMMAND> [OPTIONS]

COMMANDS:
  upkeep       Run one upkeep pass over an OKF v0.3 bundle at a pinned --as-of instant
  drift        Compare exported semantic definitions against an exported live schema
  migrate      Convert a tree into an OKF v0.3 bundle with an honest loss ledger
  queue        Print the versioned machine-readable queue JSON (or Markdown) to stdout
  completions  Print shell completion script (bash, zsh, fish, powershell)
  mcp          Start the read-only JSON-RPC 2.0 stdio MCP server
  mcp-config   Print MCP server configuration JSON (claude-code, codex, cursor, gemini)
  version      Print version and contract version

EXIT CODES:
  0  Clean pass or command succeeded (no --fail-on threshold breached)
  1  Gate failure (--fail-on threshold breached, or migrate honesty/load-bearing gate failed)
  2  Command usage, file I/O, parse error, or UNSUPPORTED_OKF_VERSION

Run `anchorwatch <COMMAND> --help` for subcommand flags.",
        env!("CARGO_PKG_VERSION"),
        anchorwatch_core::CONTRACT_VERSION
    );
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("upkeep") => run_upkeep(&args[1..]),
        Some("drift") => run_drift(&args[1..]),
        Some("migrate") => run_migrate(&args[1..]),
        Some("queue") => run_queue(&args[1..]),
        Some("completions") => run_completions(&args[1..]),
        Some("mcp") => {
            if args.get(1).is_some_and(|a| a == "-h" || a == "--help") {
                println!(
                    "usage: anchorwatch mcp\n\nStarts the read-only JSON-RPC 2.0 stdio MCP server."
                );
                return ExitCode::SUCCESS;
            }
            match mcp::run_mcp_stdio() {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("mcp server failed: {err}");
                    exit_error()
                }
            }
        }
        Some("mcp-config") => run_mcp_config(&args[1..]),
        Some("-h") | Some("--help") | Some("help") => {
            print_root_help();
            ExitCode::SUCCESS
        }
        Some("-V") | Some("--version") | Some("version") => {
            println!(
                "anchorwatch {} (contract {})",
                env!("CARGO_PKG_VERSION"),
                anchorwatch_core::CONTRACT_VERSION
            );
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("unknown command: {other}");
            eprintln!("run `anchorwatch --help` for usage");
            exit_error()
        }
        None => {
            print_root_help();
            exit_error()
        }
    }
}

fn parse_output_format(value: Option<&String>, allow_ci: bool) -> Result<OutputFormat, ExitCode> {
    match value.map(String::as_str) {
        Some("json") => Ok(OutputFormat::Json),
        Some("md") => Ok(OutputFormat::Md),
        Some("sarif") if allow_ci => Ok(OutputFormat::Sarif),
        Some("github") if allow_ci => Ok(OutputFormat::Github),
        Some(other) => {
            if allow_ci {
                eprintln!("unknown format: {other} (known: json, md, sarif, github)");
            } else {
                eprintln!("unknown format: {other} (known: json, md)");
            }
            Err(exit_error())
        }
        None => {
            if allow_ci {
                eprintln!("--format needs a value (json, md, sarif, or github)");
            } else {
                eprintln!("--format needs a value (json or md)");
            }
            Err(exit_error())
        }
    }
}

fn parse_fail_on(value: Option<&String>) -> Result<FailOn, ExitCode> {
    match value.map(String::as_str) {
        Some("error") => Ok(FailOn::Error),
        Some("warning") => Ok(FailOn::Warning),
        Some("any") => Ok(FailOn::Any),
        Some(other) => {
            eprintln!("unknown --fail-on threshold: {other} (known: error, warning, any)");
            Err(exit_error())
        }
        None => {
            eprintln!("--fail-on needs a value (error, warning, or any)");
            Err(exit_error())
        }
    }
}

fn run_upkeep(args: &[String]) -> ExitCode {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!(
            "usage: anchorwatch upkeep --bundle <path> --as-of <rfc3339> [--apply] [--attest] [--format json|md|sarif|github] [--fail-on error|warning|any]"
        );
        return ExitCode::SUCCESS;
    }
    let mut bundle: Option<PathBuf> = None;
    let mut as_of: Option<String> = None;
    let mut mode = Mode::DryRun;
    let mut attest = false;
    let mut format = OutputFormat::Json;
    let mut fail_on: Option<FailOn> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--bundle" => {
                i += 1;
                bundle = args.get(i).map(PathBuf::from);
            }
            "--as-of" => {
                i += 1;
                as_of = args.get(i).cloned();
            }
            "--apply" => mode = Mode::Apply,
            "--attest" => attest = true,
            "--format" => {
                i += 1;
                match parse_output_format(args.get(i), true) {
                    Ok(fmt) => format = fmt,
                    Err(code) => return code,
                }
            }
            "--fail-on" => {
                i += 1;
                match parse_fail_on(args.get(i)) {
                    Ok(threshold) => fail_on = Some(threshold),
                    Err(code) => return code,
                }
            }
            other => {
                eprintln!("unknown argument: {other}");
                return exit_error();
            }
        }
        i += 1;
    }
    let (Some(bundle), Some(as_of)) = (bundle, as_of) else {
        eprintln!("upkeep needs --bundle <path> and --as-of <rfc3339>");
        return exit_error();
    };
    let auditor = PerishablesAuditor {
        execute_attestations: attest,
    };
    match run_pass(&bundle, &as_of, &auditor, mode) {
        Ok(report) => {
            match format {
                OutputFormat::Json => print!("{}", report.to_json()),
                OutputFormat::Md => print!("{}", report.to_markdown()),
                OutputFormat::Sarif => print!("{}", render_upkeep_sarif(&report)),
                OutputFormat::Github => emit_upkeep_github(&report),
            }
            if upkeep_breached(&report, fail_on) {
                exit_gate_failed()
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(error) => {
            eprintln!("upkeep pass failed: {error}");
            exit_error()
        }
    }
}

fn upkeep_breached(report: &PassReport, fail_on: Option<FailOn>) -> bool {
    let Some(threshold) = fail_on else {
        return false;
    };
    match threshold {
        FailOn::Error => {
            report
                .auditor_report
                .findings
                .iter()
                .any(|f| f.severity == Severity::Error)
                || report.queue.iter().any(|q| q.priority <= 1)
        }
        FailOn::Warning => {
            !report.auditor_report.findings.is_empty()
                || report.queue.iter().any(|q| q.priority <= 1)
        }
        FailOn::Any => !report.queue.is_empty() || !report.auditor_report.findings.is_empty(),
    }
}

fn run_drift(args: &[String]) -> ExitCode {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!(
            "usage: anchorwatch drift --definitions <path> --live <path> --state <dir> --as-of <rfc3339> [--apply] [--format json|md|sarif|github] [--fail-on error|warning|any]"
        );
        return ExitCode::SUCCESS;
    }
    let mut definitions: Option<PathBuf> = None;
    let mut live: Option<PathBuf> = None;
    let mut state: Option<PathBuf> = None;
    let mut as_of: Option<String> = None;
    let mut mode = Mode::DryRun;
    let mut format = OutputFormat::Json;
    let mut fail_on: Option<FailOn> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--definitions" => {
                i += 1;
                definitions = args.get(i).map(PathBuf::from);
            }
            "--live" => {
                i += 1;
                live = args.get(i).map(PathBuf::from);
            }
            "--state" => {
                i += 1;
                state = args.get(i).map(PathBuf::from);
            }
            "--as-of" => {
                i += 1;
                as_of = args.get(i).cloned();
            }
            "--apply" => mode = Mode::Apply,
            "--format" => {
                i += 1;
                match parse_output_format(args.get(i), true) {
                    Ok(fmt) => format = fmt,
                    Err(code) => return code,
                }
            }
            "--fail-on" => {
                i += 1;
                match parse_fail_on(args.get(i)) {
                    Ok(threshold) => fail_on = Some(threshold),
                    Err(code) => return code,
                }
            }
            other => {
                eprintln!("unknown argument: {other}");
                return exit_error();
            }
        }
        i += 1;
    }
    let (Some(definitions), Some(live), Some(state), Some(as_of)) =
        (definitions, live, state, as_of)
    else {
        eprintln!(
            "drift needs --definitions <path>, --live <path>, --state <dir>, and --as-of <rfc3339>"
        );
        return exit_error();
    };
    match run_drift_check(&definitions, &live, &state, &as_of, &StubDriftAuditor, mode) {
        Ok(report) => {
            match format {
                OutputFormat::Json => print!("{}", report.to_json()),
                OutputFormat::Md => print!("{}", report.to_markdown()),
                OutputFormat::Sarif => print!("{}", render_drift_sarif(&report, &definitions)),
                OutputFormat::Github => emit_drift_github(&report, &definitions),
            }
            if drift_breached(&report, fail_on) {
                exit_gate_failed()
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(error) => {
            eprintln!("drift check failed: {error}");
            exit_error()
        }
    }
}

fn drift_breached(report: &DriftReport, fail_on: Option<FailOn>) -> bool {
    let Some(threshold) = fail_on else {
        return false;
    };
    match threshold {
        FailOn::Error => report
            .findings
            .iter()
            .any(|f| f.severity == Severity::Error),
        FailOn::Warning | FailOn::Any => !report.findings.is_empty() || !report.queue.is_empty(),
    }
}

fn run_migrate(args: &[String]) -> ExitCode {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!(
            "usage: anchorwatch migrate --profile <claude-memory|okf-native|notion|linear-docs|repo-docs> --source <dir> --out <dir> --as-of <rfc3339> [--format json|md]"
        );
        return ExitCode::SUCCESS;
    }
    let mut profile_name: Option<String> = None;
    let mut source: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut as_of: Option<String> = None;
    let mut markdown = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--profile" => {
                i += 1;
                profile_name = args.get(i).cloned();
            }
            "--source" => {
                i += 1;
                source = args.get(i).map(PathBuf::from);
            }
            "--out" => {
                i += 1;
                out = args.get(i).map(PathBuf::from);
            }
            "--as-of" => {
                i += 1;
                as_of = args.get(i).cloned();
            }
            "--format" => {
                i += 1;
                match parse_output_format(args.get(i), false) {
                    Ok(OutputFormat::Md) => markdown = true,
                    Ok(_) => markdown = false,
                    Err(code) => return code,
                }
            }
            other => {
                eprintln!("unknown argument: {other}");
                return exit_error();
            }
        }
        i += 1;
    }
    let (Some(profile_name), Some(source), Some(out), Some(as_of)) =
        (profile_name, source, out, as_of)
    else {
        eprintln!(
            "migrate needs --profile <name>, --source <dir>, --out <dir>, and --as-of <rfc3339>"
        );
        return exit_error();
    };
    let profile: Box<dyn Profile> = match profile_name.as_str() {
        "claude-memory" => Box::new(ClaudeMemoryProfile),
        "okf-native" => Box::new(OkfNativeProfile),
        "notion" => Box::new(NotionProfile),
        "linear-docs" => Box::new(LinearDocsProfile),
        "repo-docs" => Box::new(RepoDocsProfile),
        other => {
            eprintln!(
                "unknown profile: {other} (known: claude-memory, okf-native, notion, linear-docs, repo-docs)"
            );
            return exit_error();
        }
    };
    match run_migration(profile.as_ref(), &source, &out, &as_of) {
        Ok(report) => {
            if markdown {
                print!("{}", report.to_markdown());
            } else {
                print!("{}", report.to_json());
            }
            if report.gate_failed {
                exit_gate_failed()
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(error) => {
            eprintln!("migration failed: {error}");
            exit_error()
        }
    }
}

fn run_queue(args: &[String]) -> ExitCode {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("usage: anchorwatch queue (--bundle <path> | --state <dir>) [--format json|md]");
        return ExitCode::SUCCESS;
    }
    let mut target: Option<PathBuf> = None;
    let mut markdown = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--bundle" | "--state" | "--path" => {
                i += 1;
                target = args.get(i).map(PathBuf::from);
            }
            "--format" => {
                i += 1;
                match parse_output_format(args.get(i), false) {
                    Ok(OutputFormat::Md) => markdown = true,
                    Ok(_) => markdown = false,
                    Err(code) => return code,
                }
            }
            other if !other.starts_with('-') && target.is_none() => {
                target = Some(PathBuf::from(other));
            }
            other => {
                eprintln!("unknown argument: {other}");
                return exit_error();
            }
        }
        i += 1;
    }
    let Some(target) = target else {
        eprintln!("queue needs --bundle <path> or --state <dir>");
        return exit_error();
    };
    match inspect_queue_file(&target, markdown) {
        Ok(rendered) => {
            print!("{rendered}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("queue inspection failed: {err}");
            exit_error()
        }
    }
}

fn run_mcp_config(args: &[String]) -> ExitCode {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("usage: anchorwatch mcp-config <claude-code|codex|cursor|gemini>");
        return ExitCode::SUCCESS;
    }
    let Some(client) = args.first() else {
        eprintln!("mcp-config needs a client name (claude-code, codex, cursor, gemini)");
        return exit_error();
    };
    match mcp::mcp_config_json(client) {
        Ok(cfg) => {
            print!("{cfg}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{err}");
            exit_error()
        }
    }
}

fn run_completions(args: &[String]) -> ExitCode {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("usage: anchorwatch completions <bash|zsh|fish|powershell>");
        return ExitCode::SUCCESS;
    }
    let Some(shell) = args.first().map(String::as_str) else {
        eprintln!("completions needs a shell name (bash, zsh, fish, powershell)");
        return exit_error();
    };
    match completions_script(shell) {
        Some(script) => {
            print!("{script}");
            ExitCode::SUCCESS
        }
        None => {
            eprintln!("unknown shell: {shell} (known: bash, zsh, fish, powershell)");
            exit_error()
        }
    }
}

fn completions_script(shell: &str) -> Option<&'static str> {
    match shell {
        "bash" => Some(
            "_anchorwatch_completions() {\n  local cur=\"${COMP_WORDS[COMP_CWORD]}\"\n  if [[ ${COMP_CWORD} -eq 1 ]]; then\n    COMPREPLY=( $(compgen -W \"upkeep drift migrate queue completions mcp mcp-config version\" -- \"${cur}\") )\n    return 0\n  fi\n  COMPREPLY=( $(compgen -W \"--bundle --as-of --apply --attest --definitions --live --state --profile --source --out --format --fail-on --help --version\" -- \"${cur}\") )\n}\ncomplete -F _anchorwatch_completions anchorwatch\n",
        ),
        "zsh" => Some(
            "#compdef anchorwatch\n_anchorwatch() {\n  local -a cmds\n  cmds=(\n    'upkeep:Run one upkeep pass over an OKF v0.3 bundle'\n    'drift:Check semantic layer definitions against live schema'\n    'migrate:Convert a knowledge tree into an OKF v0.3 bundle'\n    'queue:Print versioned queue JSON or Markdown'\n    'completions:Generate shell completions'\n    'mcp:Start read-only stdio MCP server'\n    'mcp-config:Print MCP client configuration'\n    'version:Print version'\n  )\n  _describe 'command' cmds\n}\ncompdef _anchorwatch anchorwatch\n",
        ),
        "fish" => Some(
            "complete -c anchorwatch -f\ncomplete -c anchorwatch -n '__fish_use_subcommand' -a 'upkeep drift migrate queue completions mcp mcp-config version'\ncomplete -c anchorwatch -n '__fish_seen_subcommand_from migrate' -l profile -xa 'claude-memory okf-native notion linear-docs repo-docs'\n",
        ),
        "powershell" => Some(
            "Register-ArgumentCompleter -Native -CommandName anchorwatch -ScriptBlock {\n  param($wordToComplete, $commandAst, $cursorPosition)\n  @('upkeep','drift','migrate','queue','completions','mcp','mcp-config','version') | Where-Object { $_ -like \"$wordToComplete*\" } | ForEach-Object { [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_) }\n}\n",
        ),
        _ => None,
    }
}

fn sarif_level(priority: u8) -> &'static str {
    if priority <= 1 { "error" } else { "warning" }
}

fn sarif_document(results: Vec<Json>, rules: Vec<Json>) -> String {
    Json::obj(vec![
        (
            "$schema",
            Json::Str("https://json.schemastore.org/sarif-2.1.0.json".to_string()),
        ),
        (
            "runs",
            Json::Arr(vec![Json::obj(vec![
                ("results", Json::Arr(results)),
                (
                    "tool",
                    Json::obj(vec![(
                        "driver",
                        Json::obj(vec![
                            (
                                "informationUri",
                                Json::Str(
                                    "https://david-engelmann.github.io/anchorwatch/".to_string(),
                                ),
                            ),
                            ("name", Json::Str("anchorwatch".to_string())),
                            ("rules", Json::Arr(rules)),
                            ("version", Json::Str(env!("CARGO_PKG_VERSION").to_string())),
                        ]),
                    )]),
                ),
            ])]),
        ),
        ("version", Json::Str("2.1.0".to_string())),
    ])
    .render()
}

fn format_evidence(item: &QueueItem) -> String {
    item.evidence
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn render_upkeep_sarif(report: &PassReport) -> String {
    let mut rules_seen = std::collections::BTreeSet::new();
    let mut rules = Vec::new();
    let mut results = Vec::new();
    for item in &report.queue {
        let rule_id = item.reason.replace(' ', "_");
        if rules_seen.insert(rule_id.clone()) {
            rules.push(Json::obj(vec![
                ("id", Json::Str(rule_id.clone())),
                (
                    "shortDescription",
                    Json::obj(vec![("text", Json::Str(item.reason.clone()))]),
                ),
            ]));
        }
        let msg = format!(
            "{} on {} ({}): {}",
            item.reason,
            item.concept,
            item.state.as_str(),
            format_evidence(item)
        );
        results.push(Json::obj(vec![
            ("level", Json::Str(sarif_level(item.priority).to_string())),
            (
                "locations",
                Json::Arr(vec![Json::obj(vec![(
                    "physicalLocation",
                    Json::obj(vec![(
                        "artifactLocation",
                        Json::obj(vec![("uri", Json::Str(item.source_path.clone()))]),
                    )]),
                )])]),
            ),
            ("message", Json::obj(vec![("text", Json::Str(msg))])),
            ("ruleId", Json::Str(rule_id)),
        ]));
    }
    sarif_document(results, rules)
}

fn render_drift_sarif(report: &DriftReport, def_path: &std::path::Path) -> String {
    let uri = def_path.to_string_lossy().into_owned();
    let mut rules_seen = std::collections::BTreeSet::new();
    let mut rules = Vec::new();
    let mut results = Vec::new();
    for finding in &report.findings {
        if rules_seen.insert(finding.rule_id.clone()) {
            rules.push(Json::obj(vec![
                ("id", Json::Str(finding.rule_id.clone())),
                (
                    "shortDescription",
                    Json::obj(vec![("text", Json::Str(finding.rule_id.clone()))]),
                ),
            ]));
        }
        let level = match finding.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        let detail = finding
            .evidence
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(", ");
        results.push(Json::obj(vec![
            ("level", Json::Str(level.to_string())),
            (
                "locations",
                Json::Arr(vec![Json::obj(vec![(
                    "physicalLocation",
                    Json::obj(vec![(
                        "artifactLocation",
                        Json::obj(vec![("uri", Json::Str(uri.clone()))]),
                    )]),
                )])]),
            ),
            (
                "message",
                Json::obj(vec![(
                    "text",
                    Json::Str(format!(
                        "{} on {}: {detail}",
                        finding.rule_id, finding.artifact
                    )),
                )]),
            ),
            ("ruleId", Json::Str(finding.rule_id.clone())),
        ]));
    }
    sarif_document(results, rules)
}

fn append_step_summary(markdown: &str) {
    if let Ok(path) = std::env::var("GITHUB_STEP_SUMMARY")
        && !path.is_empty()
        && let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
    {
        use std::io::Write;
        let _ = writeln!(file, "{markdown}");
    }
}

fn emit_upkeep_github(report: &PassReport) {
    for item in &report.queue {
        let level = sarif_level(item.priority);
        println!(
            "::{level} file={}::[{}] {} ({})",
            item.source_path,
            item.reason,
            format_evidence(item),
            item.id
        );
    }
    let mut summary = format!(
        "### anchorwatch upkeep (`{}`)\n\n- As of: `{}`\n- Concepts: `{}`\n- Queue items: `{}` (`{}` raised, `{}` closed)\n\n",
        report.run_id,
        report.as_of,
        report.concept_count,
        report.queue.len(),
        report.raised,
        report.closed
    );
    if !report.queue.is_empty() {
        summary.push_str(
            "| Priority | Reason | Concept | State | ID |\n| --- | --- | --- | --- | --- |\n",
        );
        for item in &report.queue {
            summary.push_str(&format!(
                "| {} | `{}` | `{}` | `{}` | `{}` |\n",
                item.priority,
                item.reason,
                item.concept,
                item.state.as_str(),
                item.id
            ));
        }
    }
    append_step_summary(&summary);
}

fn emit_drift_github(report: &DriftReport, def_path: &std::path::Path) {
    let uri = def_path.to_string_lossy();
    for finding in &report.findings {
        let level = match finding.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        let detail = finding
            .evidence
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(", ");
        println!(
            "::{level} file={uri}::[{}] {}: {detail}",
            finding.rule_id, finding.artifact
        );
    }
    let summary = format!(
        "### anchorwatch drift (`{}`)\n\n- Format: `{}`\n- Findings: `{}`\n- Queue items: `{}` (`{}` raised, `{}` closed)\n",
        report.run_id,
        report.definitions_format,
        report.findings.len(),
        report.queue.len(),
        report.raised,
        report.closed
    );
    append_step_summary(&summary);
}

#[cfg(test)]
mod tests {
    use super::{OutputFormat, parse_output_format};

    #[test]
    fn known_formats_parse_and_unknown_ones_refuse() {
        assert_eq!(
            parse_output_format(Some(&"md".to_string()), false).ok(),
            Some(OutputFormat::Md)
        );
        assert_eq!(
            parse_output_format(Some(&"json".to_string()), false).ok(),
            Some(OutputFormat::Json)
        );
        assert_eq!(
            parse_output_format(Some(&"sarif".to_string()), true).ok(),
            Some(OutputFormat::Sarif)
        );
        assert_eq!(
            parse_output_format(Some(&"github".to_string()), true).ok(),
            Some(OutputFormat::Github)
        );
        assert!(parse_output_format(Some(&"sarif".to_string()), false).is_err());
        assert!(parse_output_format(Some(&"yaml".to_string()), true).is_err());
        assert!(parse_output_format(None, true).is_err());
    }
}
