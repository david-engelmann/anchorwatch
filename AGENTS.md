# Using and working on anchorwatch with AI agents

<!-- repo annex below this line -->

This guide covers both driving `anchorwatch` from an AI agent (CLI or read-only MCP server) and modifying the Rust workspace.

## Driving the CLI from an agent

Prefer `--format json` when inspecting structured findings programmatically, `--format sarif` for OASIS SARIF 2.1.0 code-scanning uploads, and `--format github` inside GitHub Actions workflows.

```sh
anchorwatch upkeep --bundle ./bundle --as-of 2026-11-24T00:00:00Z --format json
anchorwatch queue --bundle ./bundle --format json
anchorwatch drift --definitions ./manifest.json --live ./live-schema.json --state ./drift-state --as-of 2026-11-24T00:00:00Z --format json
anchorwatch migrate --profile notion --source ./notion-export --out ./bundle --as-of 2026-11-24T00:00:00Z --format json
anchorwatch mcp
```

### Exit code contract

| Command | `0` | `1` | `2` |
| --- | --- | --- | --- |
| `upkeep` | Pass completed (and `--fail-on` threshold not breached) | `--fail-on` threshold breached | Bad flags, unreadable bundle, malformed clock, or `UNSUPPORTED_OKF_VERSION` |
| `drift` | Check completed (and `--fail-on` threshold not breached) | `--fail-on` threshold breached | Bad flags, unreadable/unparseable snapshot, or malformed clock |
| `migrate` | Bundle written and ledger passed honesty & load-bearing gates | Ledger failed honesty gate or load-bearing loss gate | Bad flags, overlapping/non-empty output, reconciliation gap, or `UNSUPPORTED_OKF_VERSION` |
| `queue` | Queue JSON/Markdown printed to stdout | Unused | Missing/unreadable target path or malformed queue JSON |

## Read-only MCP server

`anchorwatch mcp` runs a newline-delimited JSON-RPC 2.0 server over stdio with 5 strictly read-only tools (`readOnlyHint: true`, `openWorldHint: false`): `upkeep_dry_run`, `check_drift`, `inspect_bundle`, `inspect_queue`, and `explain_reason`.

## Engineering invariants

- Preserve the engine's Never List: never edit concept bodies, stamp verification events, invent review dates, choose supersession targets, or delete files.
- Keep `anchorwatch-core` deterministic, sorted, `wasm32`-compatible, and free of ambient wall-clock reads (`SystemTime::now()`).
- Keep `Cargo.lock` free of git dependencies (`unknown-git = "deny"` in `deny.toml`).
- Avoid em dashes and en dashes across tracked docs, code comments, and SVG assets.
