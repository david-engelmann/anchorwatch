# anchorwatch

You are connected to the offline, read-only `anchorwatch` MCP server (`anchorwatch mcp`), which runs deterministic upkeep passes over OKF v0.3 knowledge bundles, checks exported semantic layer definitions against exported live schemas, inspects bundles and versioned queues, and explains queue reason codes.

All 5 tools are strictly read-only (`readOnlyHint: true`, `openWorldHint: false`) and perform zero filesystem writes and zero network requests:

- `upkeep_dry_run`: run a dry-run upkeep pass over an OKF v0.3 bundle at a pinned `--as-of` instant.
- `check_drift`: compare an exported semantic layer definition (dbt, Snowflake, Databricks, Genie, Ossie, Neo4j OGS) against an exported live schema JSON.
- `inspect_bundle`: inspect bundle snapshot hash, concept inventory, types, review dates, and declared `okf_version`.
- `inspect_queue`: read the versioned queue JSON (`schema_version = "1"`) from a bundle or drift state directory.
- `explain_reason`: explain any of the 12 queue reason codes or `AW-DRF-01..03` drift rules.
