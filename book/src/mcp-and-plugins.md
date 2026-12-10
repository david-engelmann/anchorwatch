# MCP Server & AI Client Plugins

`anchorwatch mcp` starts a zero-dependency newline-delimited JSON-RPC 2.0 stdio server exposing 5 strictly read-only tools (`readOnlyHint: true`, `openWorldHint: false`, `destructiveHint: false`, `idempotentHint: true`).

## Tools exposed

1. `upkeep_dry_run`: runs a read-only pass over `bundle` at `as_of` without writing files or executing `--attest` code.
2. `check_drift`: compares exported `definitions_path` against `live_path` at `as_of` without mutating state.
3. `inspect_bundle`: returns snapshot hash, concept inventory, review dates, and declared `okf_version`.
4. `inspect_queue`: reads `.recension/queue.json` or `drift-queue.json` and returns versioned `schema_version = "1"` JSON or Markdown.
5. `explain_reason`: explains any of the 12 queue reasons or `AW-DRF-01..03` drift rules with remediation guidance.

## Client setup snippets

```sh
anchorwatch mcp-config claude-code
anchorwatch mcp-config codex
anchorwatch mcp-config cursor
anchorwatch mcp-config gemini
```

Prebuilt plugin manifests ship in `.claude-plugin/`, `.codex-plugin/`, `.cursor-plugin/`, `gemini-extension.json`, and `skills/anchorwatch/SKILL.md`.
