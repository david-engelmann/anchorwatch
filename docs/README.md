# anchorwatch docs

This page indexes the project and names the source behind each part. The [top-level README](../README.md) explains what the engine does and shows real runs; the [Operator Handbook](https://david-engelmann.github.io/anchorwatch/) covers workflows, schemas, and operations in 12 chapters.

## Commands

| Command | What it does | Source |
| --- | --- | --- |
| `anchorwatch upkeep` | One upkeep pass over an OKF v0.3 bundle (`--apply`, `--attest`, `--format json\|md\|sarif\|github`, `--fail-on error\|warning\|any`). | `crates/anchorwatch-core/src/upkeep.rs` |
| `anchorwatch drift` | Compares an exported semantic definition against an exported live schema (`--apply`, `--format json\|md\|sarif\|github`, `--fail-on`). | `crates/anchorwatch-core/src/drift.rs` |
| `anchorwatch migrate` | Converts a tree into an OKF v0.3 bundle (`claude-memory`, `okf-native`, `notion`, `linear-docs`, `repo-docs`) with a loss ledger. | `crates/anchorwatch-core/src/migrate.rs`, `migrate_profiles.rs` |
| `anchorwatch queue` | Prints the versioned queue JSON (`schema_version = "1"`) or Markdown to stdout. | `crates/anchorwatch-core/src/queue.rs` |
| `anchorwatch completions` | Emits shell completion scripts (`bash`, `zsh`, `fish`, `powershell`). | `crates/anchorwatch-cli/src/main.rs` |
| `anchorwatch mcp` | Starts the 5-tool read-only JSON-RPC 2.0 stdio MCP server (`mcp-config` prints client snippets). | `crates/anchorwatch-cli/src/mcp.rs` |

All CLI subcommands live in `crates/anchorwatch-cli/src/main.rs`. Bundles declaring `okf_version > 0.3` fail closed with `UNSUPPORTED_OKF_VERSION` (`exit 2`).

## Queue reasons & schema

The standalone queue format is specified in [docs/schemas/queue.schema.json](schemas/queue.schema.json) (`schema_version = "1"`). Every queue item carries a stable `qi-*` identifier, `concept`, `concept_id`, `source_path`, `source_hash`, `state`, `priority`, `first_raised`, `last_confirmed`, `evidence`, and one of these reasons defined in `crates/anchorwatch-core/src/queue.rs`:

| Reason | Raised when |
| --- | --- |
| `STALE` | A concept's `stale_after` has passed (or is unparseable). |
| `LAPSED VERIFICATION` | Previously current verifications now predate the last meaningful change. |
| `TIER DROP` | The recomputed tier is lower than the last recorded tier. |
| `MALFORMED VERIFICATION` | A verification event lacks an actor or a parseable timestamp. |
| `ATTESTATION DEFECT` | Under `--attest`, an attested computation's claimed result does not recompute or cannot support the claim. |
| `SUPERSESSION DEFECT` | A supersession chain has a problem, or a `superseded_by` sits on a non-deprecated concept. |
| `PROVENANCE GAP` | A source is missing, hashed bytes drifted, or a footnote citation has no source entry. |
| `NO REVIEW DATE` | A concept has no `stale_after` at all. |
| `TYPE MISSING` | A concept tracked in `.recension/state.json` lost its `type` key. |
| `INDEX DRIFT` | An index no longer matches its directory. |
| `DEFINITION DRIFT` | A semantic layer definition references a relation, column, or type changed in the live schema. |
| `REGISTRY DRIFT` | A generated claim registry has drifted from the bundle it indexes. |

## Source map

| Area | Source |
| --- | --- |
| Bundle inventory, snapshots, `okf_version` validation, and frontmatter | `bundle.rs`, `frontmatter.rs` |
| Auditor contract and the perishables 0.3.0 adapter | `auditor.rs`, `perishables.rs` |
| Versioned queue, stable IDs, durable writes, and inspection | `queue.rs` |
| Upkeep pass (disk + pure-memory `wasm32`) | `upkeep.rs` |
| Drift check, 6 format loaders, and pure-memory check | `drift.rs` |
| Migrator, `claude-memory`, `okf-native`, `notion`, `linear-docs`, `repo-docs` | `migrate.rs`, `migrate_profiles.rs` |
| JSON, SHA-256, and time helpers | `json.rs`, `sha256.rs`, `time.rs` |

All paths are under `crates/anchorwatch-core/src/`. Integration tests live in `crates/anchorwatch-core/tests/` and `crates/anchorwatch-cli/tests/`.

## Guides and demos

- [WHY-ANCHORWATCH.md](WHY-ANCHORWATCH.md): problem statement, mechanism, measured results, and reproduction steps.
- [DRIFT.md](DRIFT.md): semantic-layer drift guide, input shapes, and rules (`AW-DRF-01..03`).
- [examples/](../examples/): runnable demos (`upkeep-demo.sh`, `upkeep-apply.sh`, `drift-demo.sh`) with verbatim `.out` files.
