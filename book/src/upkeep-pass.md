# The Upkeep Pass & Hard Boundaries

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="media/upkeep-pipeline-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="media/upkeep-pipeline-light.svg">
  <img alt="anchorwatch deterministic upkeep pass pipeline" src="media/upkeep-pipeline-dark.svg" width="100%">
</picture>

Every `anchorwatch upkeep` pass runs in a fixed deterministic order:

1. **Snapshot intake**: sorted traversal of non-hidden Markdown files (skipping symlinks), computing a SHA-256 tree snapshot hash and validating declared `okf_version` (`<= 0.3`).
2. **Audit intake**: calls the `perishables` trust auditor at the pinned `--as-of` instant.
3. **Lapse & absence derivation**: converts `STALE_BUT_STABLE`, `UNPARSEABLE_STALE_AFTER`, `MALFORMED_VERIFICATION`, `PROVENANCE_GAP`, `SUPERSESSION_DEFECT`, `ATTESTATION_DEFECT`, missing `stale_after` (`NO REVIEW DATE`), and tier drops (`TIER DROP`) into queue items.
4. **Type guard & registry check**: checks `.recension/state.json` for stripped `type` keys (`TYPE MISSING`) and validates any generated claim registry (`REGISTRY DRIFT`).
5. **Index drift**: compares each directory's `index.md` links against its concepts and detects hand-written prose.
6. **Queue merge**: preserves `first_raised` and reviewer-set `claimed` / `waived` states, confirms active items, and closes resolved items on observed evidence.
7. **Apply writes** (only with `--apply`): atomically renames queue/state files via sibling `.tmp` files and updates `log.md` newest-first.

## The Never List

- Never edits the body or meaning of a concept document.
- Never stamps a `verified[]` event.
- Never invents or extends a `stale_after` review date.
- Never chooses a `superseded_by` target.
- Never deletes a file (except cleaning up legacy `upkeep/queue.*` residue after migrating to `.recension/`).
- Never overwrites an `index.md` that contains hand-written prose.
