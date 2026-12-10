# Cross-Ecosystem Semantic Drift

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="media/drift-and-migration-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="media/drift-and-migration-light.svg">
  <img alt="anchorwatch semantic drift and profile migration" src="media/drift-and-migration-dark.svg" width="100%">
</picture>

`anchorwatch drift` checks exported semantic-layer definitions against an exported live warehouse schema offline. It never connects to a warehouse and never holds vendor credentials.

## Supported definition shapes (content-routed)

| Format ID | Ecosystem | Declared type checking |
| --- | --- | --- |
| `dbt-semantic-manifest` | dbt Semantic Layer JSON | Column/relation existence |
| `ossie-semantic-model` | Apache Ossie JSON & YAML | Column, relation, and type family |
| `snowflake-semantic-view` | Snowflake Semantic View YAML | Column, relation, and type family |
| `databricks-metric-view` | Databricks Metric View YAML | Column, join, and relation existence |
| `databricks-genie-space` | Databricks Genie Space JSON | Column configs and relation existence |
| `neo4j-ontology-graph-spec` | Neo4j Ontology Graph Spec JSON & YAML | Mapped column, relation, and Neo4j type family |

## Live schema JSON shape

```json
{
  "tables": {
    "analytics.orders": {
      "columns": [
        { "name": "order_id", "type": "integer" },
        { "name": "orderdate", "type": "date" }
      ]
    }
  }
}
```

## Drift rules

- `AW-DRF-01` (`error`): referenced relation or column is absent from the live schema with no single rename candidate.
- `AW-DRF-02` (`warning`): referenced column is absent and exactly one normalized rename candidate exists in the live table (for example `order_date` -> `orderdate`).
- `AW-DRF-03` (`error`): column exists, but its declared type family differs from the live type family.
