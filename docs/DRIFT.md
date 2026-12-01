# The drift check

`anchorwatch drift` compares one exported semantic layer definition against one exported live warehouse schema and queues every column reference that no longer holds. It never connects to a warehouse and never holds a credential: both inputs are files you export. The check lives in `crates/anchorwatch-core/src/drift.rs` (`run_drift_check`), and the command line wiring in `crates/anchorwatch-cli/src/main.rs`.

## Run it

From the repository root, `sh examples/drift-demo.sh` checks the dbt semantic manifest in `examples/drift/manifest.json` against a live export that dropped one column and renamed another, then checks again against a fixed export. Its real output is `examples/drift-demo.out`. The first check, applied:

```text
## Findings

- AW-DRF-01 on orders.measure.revenue (error)
- AW-DRF-02 on orders.dimension.ordered_on (warning)

## Queue

- orders.measure.revenue DEFINITION DRIFT [open; first raised run-f855bf12b419; last confirmed run-f855bf12b419]
- orders.dimension.ordered_on DEFINITION DRIFT [open; first raised run-f855bf12b419; last confirmed run-f855bf12b419]

Raised 2 new items; closed 0 items.
```

The second check, against `examples/drift/live-fixed.json`, finds nothing and closes both items: `Raised 0 new items; closed 2 items.`

## Inputs

| Flag | Meaning |
| --- | --- |
| `--definitions PATH` | The exported definition. Its shape is detected from the document's contents, not its file name. |
| `--live PATH` | The live schema export, in the one JSON shape below. |
| `--state DIR` | Where the drift queue and the check state live between runs. |
| `--as-of RFC3339` | The pinned instant the check reports against. |
| `--apply` | Write the queue and the state. Without it, the check reads the state and writes nothing. |
| `--format md` | Print the Markdown report instead of the default JSON. |

Definition shapes read, as named in each report's `format` field: `dbt-semantic-manifest`, `snowflake-semantic-view`, `databricks-metric-view`, `databricks-genie-space`, `ossie-semantic-model` (JSON or YAML) and `neo4j-ontology-graph-spec` (JSON or YAML).

The live schema is a JSON object whose `tables` object maps each relation name to an object with a `columns` array. Each column is an object with a `name` and an optional `type` (`load_live_schema`). `examples/drift/live-drifted.json` is a complete example.

## What is queued

Every finding becomes a `DEFINITION DRIFT` queue item on the definition element that holds the reference, for example `orders.measure.revenue`.

| Rule | Severity | Raised when |
| --- | --- | --- |
| `AW-DRF-01` | error | The referenced relation is absent from the live schema, or the referenced column is absent with no single rename candidate. |
| `AW-DRF-02` | warning | The referenced column is absent and exactly one live column matches it once underscores, hyphens and case are ignored. The candidate is named in the evidence (`orderdate` for `order_date` in the example). |
| `AW-DRF-03` | error | The column exists, but its declared type family differs from the live type family. |

The JSON report carries each finding's evidence: the file, the relation, the column, the observation and, for a rename, the candidate.

## Across checks

The state directory gives the queue a memory. An item keeps the run that first raised it, records the last run that confirmed it, and closes only when a later check observes that the reference holds again. A check that finds no previous queue notes that it establishes the drift baseline. Applying writes `drift-queue.json`, `drift-queue.md` and `drift-state.json` into the state directory.

The command exits 0 whenever the check runs, with or without findings, and 1 when its arguments are incomplete or an input cannot be read or parsed. Gate on the report's findings or queue, not on the exit code.
