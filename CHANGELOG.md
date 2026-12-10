# Changelog

All notable changes to `anchorwatch` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.1] - 2026-12-10

### Changed
- Added full `LICENSE-MIT` and `LICENSE-APACHE` license texts alongside the dual-license notice.
- Switched README media (`<picture>`, SVG diagrams, `demo.gif`) and repository file links to absolute GitHub URLs so `crates.io` renders all images cleanly.
- Embedded brand lockup, terminal walkthrough `demo.gif`, and architecture diagrams directly into the 12-chapter `mdBook` operator handbook (`book/`).

## [0.1.0] - 2026-12-10

### Added
- Deterministic OKF v0.3 upkeep engine (`anchorwatch upkeep`): `stale_after` freshness, verification currency & tier-drop detection, supersession graph audit, provenance hashing, claim-registry verification, prose-safe index regeneration, manifest-backed `type` restoration, and newest-first `log.md` updates.
- Cross-ecosystem semantic layer drift check (`anchorwatch drift`): content-routed loaders for dbt semantic manifests, Snowflake semantic views, Databricks metric views, Databricks Genie spaces, Apache Ossie models (JSON/YAML), and Neo4j Ontology Graph Specifications (`AW-DRF-01`, `AW-DRF-02` single rename candidate, `AW-DRF-03` type family drift).
- Profile-based OKF v0.3 migrator (`anchorwatch migrate`) with per-construct loss ledger honesty and load-bearing gates across five profiles: `claude-memory`, `okf-native` (v0.1/v0.2 path rewrite), `notion`, `linear-docs`, and `repo-docs`.
- Fail-closed `UNSUPPORTED_OKF_VERSION` check refusing bundles declaring `okf_version` newer than `0.3`.
- Versioned machine-readable queue JSON (`schema_version = "1"`, `docs/schemas/queue.schema.json`) with stable `qi-*` item IDs, `concept_id`, `source_path`, and `source_hash`, plus `anchorwatch queue` stdout inspection.
- CLI launch ergonomics: `-h`/`--help`, `-V`/`--version`, `--format json|md|sarif|github` (`$GITHUB_STEP_SUMMARY`), opt-in `--fail-on error|warning|any` (strict `0`/`1`/`2` CI exit contract), and `anchorwatch completions <bash|zsh|fish|powershell>`.
- Zero-dependency JSON-RPC 2.0 stdio MCP server (`anchorwatch mcp`) exposing 5 strictly read-only tools plus `anchorwatch mcp-config` and multi-client plugin bundles (Claude Code, Codex, Cursor, Gemini CLI).
- Pure-memory `wasm32-unknown-unknown` core seam and Zero-Server WASM Upkeep & Drift Workbench (`playground/`).
- Composite GitHub Action (`action.yml`), SHA256SUMS-verified `install.sh` and `install.ps1`, Homebrew formula (`packaging/homebrew/anchorwatch.rb`), 12-chapter mdBook handbook (`book/`), and SLSA release workflow.
