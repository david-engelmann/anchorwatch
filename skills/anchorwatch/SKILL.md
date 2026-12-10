---
name: anchorwatch
description: Deterministic upkeep engine for OKF v0.3 knowledge bundles, versioned re-verification queues, cross-ecosystem semantic drift checks, and lossless-accounted bundle migration.
---

# anchorwatch

Use `anchorwatch` whenever you maintain Open Knowledge Format (OKF v0.3) knowledge bundles, inspect re-verification queues, migrate knowledge trees (Notion, Linear Documents, repository Markdown docs, agent memory, or OKF v0.1/v0.2), or check exported semantic layer definitions against exported warehouse schemas.

## Hard Boundaries (Never List)

`anchorwatch` is strictly mechanical:
- It never edits the meaning of a concept body.
- It never stamps verification events or invents review dates.
- It never chooses supersession targets or deletes files.
- `anchorwatch drift` never connects to a warehouse or holds vendor credentials.
- `anchorwatch mcp` is strictly read-only (`readOnlyHint: true`, `openWorldHint: false`).

## CLI Commands

- `anchorwatch upkeep --bundle <dir> --as-of <rfc3339> [--apply] [--attest] [--format json|md|sarif|github] [--fail-on error|warning|any]`
- `anchorwatch drift --definitions <path> --live <path> --state <dir> --as-of <rfc3339> [--apply] [--format json|md|sarif|github] [--fail-on error|warning|any]`
- `anchorwatch migrate --profile <claude-memory|okf-native|notion|linear-docs|repo-docs> --source <dir> --out <dir> --as-of <rfc3339> [--format json|md]`
- `anchorwatch queue --bundle <dir> [--format json|md]`
- `anchorwatch mcp`

## Exit Codes

- `0`: clean pass or command succeeded (no `--fail-on` threshold breached).
- `1`: gate failure (`--fail-on` threshold breached, or `migrate` honesty/load-bearing gate failed).
- `2`: usage error, unreadable path, malformed input, or `UNSUPPORTED_OKF_VERSION` (`okf_version > 0.3`).

## Read-Only MCP Tools

1. `upkeep_dry_run`
2. `check_drift`
3. `inspect_bundle`
4. `inspect_queue`
5. `explain_reason`
