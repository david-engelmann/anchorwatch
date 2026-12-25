<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/david-engelmann/anchorwatch/main/docs/media/anchorwatch-lockup-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/david-engelmann/anchorwatch/main/docs/media/anchorwatch-lockup-light.svg">
  <img alt="anchorwatch v0.1.1 lockup" src="https://raw.githubusercontent.com/david-engelmann/anchorwatch/main/docs/media/anchorwatch-lockup-dark.svg" width="100%">
</picture>

# anchorwatch

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/david-engelmann/anchorwatch/main/docs/assets/hero-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/david-engelmann/anchorwatch/main/docs/assets/hero-light.svg">
  <img alt="anchorwatch v0.1.1 overview" src="https://raw.githubusercontent.com/david-engelmann/anchorwatch/main/docs/assets/hero-dark.svg" width="100%">
</picture>

`anchorwatch` is a deterministic upkeep engine for knowledge bundles written in the Open Knowledge Format, OKF v0.3. A bundle that nobody maintains quietly goes stale: review dates pass, verification lapses, one document replaces another without the replacement being recorded, indexes drift, and semantic-layer metrics point at dropped warehouse columns. `anchorwatch` runs the scheduled pass that catches every defect, tracks items in a versioned queue with stable identifiers, and writes down exactly what it did.

[![CI](https://github.com/david-engelmann/anchorwatch/actions/workflows/ci.yml/badge.svg)](https://github.com/david-engelmann/anchorwatch/actions/workflows/ci.yml) [![Crates.io](https://img.shields.io/crates/v/anchorwatch-cli.svg)](https://crates.io/crates/anchorwatch-cli) [![Docs.rs](https://docs.rs/anchorwatch-core/badge.svg)](https://docs.rs/anchorwatch-core) [![Handbook](https://img.shields.io/badge/handbook-mdBook-22d3ee.svg)](https://david-engelmann.github.io/anchorwatch/) [![WASM Workbench](https://img.shields.io/badge/workbench-WASM-f59e0b.svg)](https://david-engelmann.github.io/anchorwatch/playground/) [![Release v0.1.1](https://img.shields.io/github/v/release/david-engelmann/anchorwatch)](https://github.com/david-engelmann/anchorwatch/releases/tag/v0.1.1) [![Rust 1.100+](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](https://github.com/david-engelmann/anchorwatch/blob/main/Cargo.toml) [![License MIT/Apache-2.0](https://img.shields.io/badge/license-MIT%2FApache--2.0-blue.svg)](https://github.com/david-engelmann/anchorwatch/blob/main/LICENSE) [![M8ven Score](https://m8ven.ai/badge/mcp/david-engelmann/anchorwatch)](https://m8ven.ai/mcp/david-engelmann/anchorwatch?s=readme)

[Run it](#run-it-from-a-clone) | [Install](#install) | [WASM Workbench](https://david-engelmann.github.io/anchorwatch/playground/) | [Exit Codes](#output-and-exit-code-contract) | [Architecture](#architecture) | [Use in CI](#use-in-ci) | [MCP & Plugins](#mcp-server-and-ai-client-plugins) | [Docs](#docs)

## Live terminal walkthrough and browser WASM Workbench

![anchorwatch CLI walkthrough recording](https://raw.githubusercontent.com/david-engelmann/anchorwatch/main/docs/media/demo.gif)

Try the real Rust upkeep pass, time-travel `--as-of` tier decay, multi-pass index auto-healing, type-stripping guard, and semantic drift detection directly in your browser with zero server calls on the [Zero-Server WASM Upkeep & Drift Workbench](https://david-engelmann.github.io/anchorwatch/playground/).

## Run it from a clone

The repository carries a three-concept example bundle in [examples/bundle/](https://github.com/david-engelmann/anchorwatch/tree/main/examples/bundle): one concept past its review date, one with no review date, and one deprecated concept whose replacement does not exist. Run one dry-run pass at a pinned date:

```sh
git clone https://github.com/david-engelmann/anchorwatch
cd anchorwatch
cargo build --locked -p anchorwatch-cli
target/debug/anchorwatch upkeep --bundle examples/bundle --as-of 2026-11-24T00:00:00Z --format md
```

Real output. The pass exits `0`, queues four items for a reviewer (person or agent), and writes nothing:

```text
# Upkeep pass run-36e62ede19ee

As of 2026-11-24T00:00:00Z. Mode dry-run. Bundle snapshot b76b74352f98. 3 concepts. Auditor perishables (schema 2).

Queue: 4 items, 4 raised by this pass, 0 closed on evidence.

## Queue

- SUPERSESSION DEFECT on concepts/old-pricing.md (open): rule_id DANGLING_SUPERSEDED_BY, detail superseded_by concepts/pricing.md does not resolve to a concept in the bundle
- NO REVIEW DATE on concepts/old-pricing.md (open): stale_after (absent)
- STALE on concepts/refund-window.md (open): rule_id STALE_BUT_STABLE, detail stale_after 2026-11-01 has passed at the pinned clock and the concept still presents as stable. Stale means check again, it does not mean false
- NO REVIEW DATE on concepts/support-hours.md (open): stale_after (absent)

## Auditor findings

- DANGLING_SUPERSEDED_BY on concepts/old-pricing.md (error)
- STALE_BUT_STABLE on concepts/refund-window.md (warning)

## Actions

- dry-run: no files written

## Notes

- no previous pass state; this pass establishes the tier baseline
```

Runnable demo scripts and verbatim recorded transcripts live in [examples/](https://github.com/david-engelmann/anchorwatch/tree/main/examples): [examples/upkeep-demo.sh](https://github.com/david-engelmann/anchorwatch/blob/main/examples/upkeep-demo.sh) ([.out](https://github.com/david-engelmann/anchorwatch/blob/main/examples/upkeep-demo.out)), [examples/upkeep-apply.sh](https://github.com/david-engelmann/anchorwatch/blob/main/examples/upkeep-apply.sh) ([.out](https://github.com/david-engelmann/anchorwatch/blob/main/examples/upkeep-apply.out)), and [examples/drift-demo.sh](https://github.com/david-engelmann/anchorwatch/blob/main/examples/drift-demo.sh) ([.out](https://github.com/david-engelmann/anchorwatch/blob/main/examples/drift-demo.out)).

## Install

Install prebuilt binaries (`Linux x86_64/aarch64`, `macOS aarch64/x86_64`, `Windows x86_64`) verified against `SHA256SUMS.txt`, or install via Cargo, `cargo-binstall`, or Homebrew:

```sh
# Prebuilt binary (POSIX, SHA256SUMS-verified)
curl -fsSL https://raw.githubusercontent.com/david-engelmann/anchorwatch/v0.1.1/install.sh | sh

# Cargo / cargo-binstall / Homebrew
cargo install anchorwatch-cli --locked
cargo binstall anchorwatch-cli
brew install --formula packaging/homebrew/anchorwatch.rb
```

Windows PowerShell (`x86_64-pc-windows-msvc`):

```powershell
irm https://raw.githubusercontent.com/david-engelmann/anchorwatch/v0.1.1/install.ps1 | iex
```

Generate shell completions (`bash`, `zsh`, `fish`, or `powershell`):

```sh
anchorwatch completions zsh > ~/.zfunc/_anchorwatch
```

## Output and exit code contract

All subcommands emit deterministic `json` by default (`--format md` for Markdown; `--format sarif` and `--format github` on `upkeep` and `drift`), so CI steps and Librarian agents can gate directly on stdout and exit status:

| Command | `0` | `1` | `2` |
| --- | --- | --- | --- |
| `upkeep` | Pass completed (and `--fail-on` threshold not breached) | `--fail-on error\|warning\|any` threshold breached | Bad flags, unreadable bundle, malformed clock, or `UNSUPPORTED_OKF_VERSION` |
| `drift` | Check completed (and `--fail-on` threshold not breached) | `--fail-on error\|warning\|any` threshold breached | Bad flags, unreadable/unparseable snapshot, or malformed clock |
| `migrate` | Bundle written and ledger passed honesty & load-bearing gates | Honesty gate (all-`Mapped`) or load-bearing `Lost` gate failed | Bad flags, overlapping/non-empty output, reconciliation gap, or `UNSUPPORTED_OKF_VERSION` |
| `queue` | Versioned queue JSON (`schema_version = "1"`) or Markdown printed | Unused | Missing/unreadable target path or malformed queue JSON |

## Scope and boundaries

| anchorwatch does | anchorwatch does not |
| --- | --- |
| Queue stale, lapsed, unreviewed, and defective concepts with stable `qi-*` IDs and evidence | Edit the meaning of a document |
| Regenerate indexes whose link sets drifted | Touch an index that carries hand-written prose |
| Restore a stripped `type` key from `.recension/state.json` | Stamp a verification event or invent a review date |
| Report supersession defects and registry drift | Choose what supersedes what, or delete a file |
| Re-execute declared computations only when `--attest` is passed | Spawn an interpreter by default or in `mcp` / `wasm32` |
| Compare exported definitions against an exported live schema | Connect to a warehouse or hold a vendor credential |
| Fail closed (`UNSUPPORTED_OKF_VERSION`) on `okf_version > 0.3` | Silently parse or migrate an unknown future OKF version |
| Produce byte-identical reports for the same bundle and `--as-of` | Schedule itself: cron or CI runs it |

## Architecture

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/david-engelmann/anchorwatch/main/docs/media/upkeep-pipeline-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/david-engelmann/anchorwatch/main/docs/media/upkeep-pipeline-light.svg">
  <img alt="anchorwatch deterministic upkeep pass pipeline" src="https://raw.githubusercontent.com/david-engelmann/anchorwatch/main/docs/media/upkeep-pipeline-dark.svg" width="100%">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/david-engelmann/anchorwatch/main/docs/media/queue-lifecycle-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/david-engelmann/anchorwatch/main/docs/media/queue-lifecycle-light.svg">
  <img alt="anchorwatch versioned queue lifecycle" src="https://raw.githubusercontent.com/david-engelmann/anchorwatch/main/docs/media/queue-lifecycle-dark.svg" width="100%">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/david-engelmann/anchorwatch/main/docs/media/drift-and-migration-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/david-engelmann/anchorwatch/main/docs/media/drift-and-migration-light.svg">
  <img alt="anchorwatch semantic drift and profile migration" src="https://raw.githubusercontent.com/david-engelmann/anchorwatch/main/docs/media/drift-and-migration-dark.svg" width="100%">
</picture>

## Measured throughput

Measured locally with `cargo run --release --locked -p anchorwatch-core --example bench` on Apple Silicon (`v0.1.0`). Release binary size (`target/release/anchorwatch`): `1.75 MiB` (`1,834,480` bytes), with zero third-party crates beyond `perishables` (`0.3.0`).

| Operation | Latency per op | Throughput |
| --- | --- | --- |
| `drift::dbt_audit` (in-memory) | `5,819 ns/op` | `171,844 ops/s` |
| `drift::snowflake_yaml_parse_and_audit` | `8,402 ns/op` | `119,013 ops/s` |
| `bundle::snapshot_hash` (3 concepts) | `11,992 ns/op` | `83,386 ops/s` |
| `upkeep::run_pass` (`examples/bundle`) | `970,905 ns/op` | `1,030 ops/s` |
| `migrate::okf_native` (`examples/bundle`) | `11,889,221 ns/op` | `84 ops/s` |

## Commands and capabilities

### The upkeep pass & versioned queue

`anchorwatch upkeep` walks a bundle at a pinned `--as-of` instant, consumes trust checks from [`perishables`](https://github.com/david-engelmann/perishables), audits declared supersessions, checks provenance hashes and claim registries, flags concepts missing `stale_after`, regenerates prose-free indexes, restores stripped `type` keys from `.recension/state.json`, and writes a newest-first `log.md` entry in `--apply` mode.

Every actionable item lands in `.recension/queue.json` and `.recension/queue.md` under `schema_version: "1"` ([docs/schemas/queue.schema.json](https://github.com/david-engelmann/anchorwatch/blob/main/docs/schemas/queue.schema.json)), carrying a stable `id` (`qi-<12 hex>`), `concept`, `concept_id`, `source_path`, `source_hash`, `reason`, `state`, `priority`, `first_raised`, `last_confirmed`, and `evidence`. Items preserve reviewer-set `claimed`/`waived` states and close only when a subsequent pass observes the condition is gone (dropping closed items from the active queue on the next pass). Inspect the queue at any time with:

```sh
anchorwatch queue --bundle ./bundle --format json
```

### The drift check

`anchorwatch drift` compares exported semantic layer definitions against an exported live warehouse schema without network connections or vendor credentials. Definitions are routed by content across six shapes: **dbt semantic manifests**, **Apache Ossie** (JSON/YAML), **Snowflake semantic views**, **Databricks metric views**, **Databricks Genie spaces**, and **Neo4j Ontology Graph Specification** documents. Findings emit `AW-DRF-01` (dropped relation/column), `AW-DRF-02` (unique rename candidate), and `AW-DRF-03` (declared vs live type family mismatch). See [docs/DRIFT.md](https://github.com/david-engelmann/anchorwatch/blob/main/docs/DRIFT.md).

### The migrator (5 profiles + honesty gate)

`anchorwatch migrate` converts an existing knowledge tree into an OKF v0.3 bundle accompanied by `LOSS-LEDGER.md`, `loss-ledger.json`, and `.recension/state.json`. Every construct found is reconciled against the ledger; runs claiming zero loss (`honesty_gate_failed`) or recording load-bearing loss fail visibly with exit `1`. Bundles declaring `okf_version > 0.3` fail closed with `UNSUPPORTED_OKF_VERSION` (exit `2`).

Five profiles ship in the binary:

- `notion`: converts Notion API JSON exports (pages, blocks, database rows), keeping page/block IDs as `sources` entries + `[^b-...]` footnote citations and mapping `Owner`, `Last checked`, and `Status` to OKF `owner`, `verified[]`, and `status`.
- `linear-docs`: converts Linear Documents JSON exports with `[^doc-...]` provenance citations, `owner`/`lastChecked`/`status` mapping, and `x-linear-*` extension preservation.
- `repo-docs`: walks repository Markdown trees, recording SHA-256 `sources` provenance (`[^src]`), mapping `owner`/`last_checked`/`status`/`title`, and preserving custom frontmatter under `x-repo-*`.
- `claude-memory`: converts agent-runtime memory trees (people/group pages, `MEMORY.md`, dated daily logs split by section).
- `okf-native`: converts existing OKF v0.1/v0.2/v0.3 bundles, rewriting root-relative v0.1/v0.2 path values to leading-slash v0.3 targets.

## Use in CI

Adopt the pinned composite GitHub Action with SARIF 2.1.0 Code Scanning upload or GitHub workflow annotations (`--fail-on error`):

```yaml
- uses: david-engelmann/anchorwatch@v0.1.1
  with:
    command: upkeep
    bundle: .
    format: sarif
    fail-on: error
    sarif-file: anchorwatch.sarif
```

Or run `anchorwatch` directly in any CI step:

```sh
anchorwatch upkeep --bundle ./bundle --as-of 2026-11-24T00:00:00Z --format github --fail-on error
```

## MCP server and AI client plugins

`anchorwatch mcp` starts a zero-dependency newline-delimited JSON-RPC 2.0 stdio MCP server exposing 5 strictly read-only tools (`readOnlyHint: true`, `openWorldHint: false`): `upkeep_dry_run`, `check_drift`, `inspect_bundle`, `inspect_queue`, and `explain_reason`.

```sh
anchorwatch mcp-config claude-code
anchorwatch mcp-config codex
anchorwatch mcp-config cursor
anchorwatch mcp-config gemini
```

Repository plugin manifests ship for Claude Code (`.claude-plugin/`), Codex (`.codex-plugin/`), Cursor (`.cursor-plugin/`), Gemini CLI (`gemini-extension.json`), and Agent Skills (`skills/anchorwatch/SKILL.md`), audited in CI by the Hashgraph Online AI Plugin Scanner (`100/100`).

## Related knowledge cluster repos

- [perishables](https://github.com/david-engelmann/perishables): point-in-time OKF v0.3 trust auditor and 7-ecosystem semantic-layer grader consumed through `perishables-core`.
- [almanac-ai](https://github.com/david-engelmann/almanac-ai): three-way drift gate for Agentic Resource Discovery (ARD) catalogs.
- [onrecord](https://github.com/david-engelmann/onrecord): append-only, hash-chained claim ledger and tamper detector.

## Docs

- [Operator Handbook (mdBook)](https://david-engelmann.github.io/anchorwatch/): 12-chapter guide, WASM Workbench, and Rustdoc API reference.
- [docs/README.md](https://github.com/david-engelmann/anchorwatch/blob/main/docs/README.md): commands, queue reasons, schema links, and source map.
- [docs/WHY-ANCHORWATCH.md](https://github.com/david-engelmann/anchorwatch/blob/main/docs/WHY-ANCHORWATCH.md): problem statement, measured results, and reproduction commands.
- [docs/DRIFT.md](https://github.com/david-engelmann/anchorwatch/blob/main/docs/DRIFT.md): semantic-layer drift guide and fixtures.
- [docs/schemas/queue.schema.json](https://github.com/david-engelmann/anchorwatch/blob/main/docs/schemas/queue.schema.json): JSON Schema (draft 2020-12) for the versioned queue.
- [examples/](https://github.com/david-engelmann/anchorwatch/tree/main/examples): example bundles, drift snapshots, and recorded shell demos.
