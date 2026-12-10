# The Re-Verification Queue & Schema

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="media/queue-lifecycle-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="media/queue-lifecycle-light.svg">
  <img alt="anchorwatch versioned queue lifecycle" src="media/queue-lifecycle-dark.svg" width="100%">
</picture>

The re-verification queue is the shared coordination surface between `anchorwatch`, human reviewers, and Librarian agents. It lives under `.recension/queue.json` (with a Markdown twin at `.recension/queue.md`) so bundle content validators never confuse state files for concepts.

## Versioned JSON format (`schema_version = "1"`)

The complete JSON Schema (draft 2020-12) is published at [docs/schemas/queue.schema.json](https://github.com/david-engelmann/anchorwatch/blob/main/docs/schemas/queue.schema.json).

Every queue item includes:
- `id`: deterministic stable identifier (`qi-<12 hex>`) derived from `(concept, reason)` via SHA-256.
- `concept`: bundle-relative path (or semantic artifact ID).
- `concept_id`: normalized concept ID without `.md`.
- `source_path`: file path associated with the queued item.
- `source_hash`: lowercase hex SHA-256 digest of the source bytes at evaluation time.
- `reason`: one of the 12 fixed vocabulary reason codes.
- `state`: `open`, `claimed`, `waived`, or `done`.
- `priority`: `0` (human-reviewed `TIER DROP`), `1` (error-severity findings), or `2` (warnings and review gaps).
- `first_raised` / `last_confirmed`: deterministic `run-*` identifiers.
- `evidence`: key-value evidence map.

## Inspecting the queue

```sh
anchorwatch queue --bundle ./bundle --format json
anchorwatch queue --state ./drift-state --format md
```

## Lifecycle & evidence-based closure

1. Pass `N` raises an item (`open`) with `first_raised = run-N` and a stable `qi-*` ID.
2. A reviewer (person or agent) may set `claimed` or `waived` in the queue file; subsequent passes preserve that state and update `last_confirmed`.
3. Once a subsequent pass observes that the underlying condition no longer holds, `closed` increments and the closed item drops out of the active queue.
4. All queue and pass-state writes rename atomically over sibling `.tmp` files so a crash never produces a torn JSON file.
