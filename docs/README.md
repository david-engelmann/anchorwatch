# anchorwatch docs

This page indexes the project and names the source behind each part. The top-level README explains what the engine does and shows a real run.

## Write up

[WHY-ANCHORWATCH.md](WHY-ANCHORWATCH.md) covers the problem, why it matters now, the mechanism, and measured results with the commands that reproduce them.

## Commands

| Command | What it does | Source |
| --- | --- | --- |
| `anchorwatch upkeep` | One upkeep pass over a bundle. Dry run by default; `--apply` writes the queue, pass state, regenerated indexes, any type restoration and a log entry; `--attest` re-executes declared computations. | `crates/anchorwatch-core/src/upkeep.rs` |
| `anchorwatch drift` | One comparison of an exported definition against an exported live schema, with its own queue and state under `--state`. Guide: [DRIFT.md](DRIFT.md). | `crates/anchorwatch-core/src/drift.rs` |
| `anchorwatch migrate` | Converts one tree into an OKF v0.3 bundle with the named profile (`claude-memory` or `okf-native`) and writes the loss ledger. | `crates/anchorwatch-core/src/migrate.rs` |

All three print a JSON report by default and a Markdown report with `--format md`. The command line entry point is `crates/anchorwatch-cli/src/main.rs`.

## Queue reasons

Every queue item carries one of these reasons, defined in `crates/anchorwatch-core/src/queue.rs`.

| Reason | Raised when |
| --- | --- |
| `STALE` | A concept's `stale_after` has passed. |
| `LAPSED VERIFICATION` | A verification predates the last change. |
| `TIER DROP` | The recomputed tier is lower than the last recorded tier. |
| `MALFORMED VERIFICATION` | A verification event lacks an actor or a parseable timestamp. |
| `ATTESTATION DEFECT` | An attested computation's claimed result does not recompute, or no computation can support the claim. |
| `SUPERSESSION DEFECT` | A supersession chain has a problem, or a supersession is proposed. |
| `PROVENANCE GAP` | A source is missing or cannot be resolved. |
| `NO REVIEW DATE` | A concept has no `stale_after` at all. |
| `TYPE MISSING` | A concept lost its `type` key. |
| `INDEX DRIFT` | An index no longer matches its directory. |
| `DEFINITION DRIFT` | A semantic layer definition references a column the live schema no longer carries, or carries changed. |
| `REGISTRY DRIFT` | A generated claim registry has drifted from the bundle it indexes. |

## Source map

| Area | Source |
| --- | --- |
| Bundle inventory, snapshots and frontmatter | `bundle.rs`, `frontmatter.rs` |
| Auditor contract and the perishables adapter | `auditor.rs`, `perishables.rs` |
| Queue, items and their state | `queue.rs` |
| Upkeep pass | `upkeep.rs` |
| Drift check and its loaders | `drift.rs` |
| Migrator, profiles and loss ledger | `migrate.rs` |
| JSON, SHA-256 and time helpers | `json.rs`, `sha256.rs`, `time.rs` |

All paths are under `crates/anchorwatch-core/src/`. Integration tests live in `crates/anchorwatch-core/tests/`.

## Examples

`examples/upkeep-demo.sh` runs a dry-run pass over `examples/bundle` and `examples/upkeep-demo.out` is its real output. Run it from the repository root.

`examples/drift-demo.sh` runs two applied drift checks over the fixtures in `examples/drift` (a dbt semantic manifest, a drifted live schema and a fixed one) and `examples/drift-demo.out` is its real output. See [DRIFT.md](DRIFT.md).
