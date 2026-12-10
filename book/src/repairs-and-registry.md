# Indexes, Type Guard & Claim Registry

## Prose-safe index regeneration

Directory `index.md` files frequently fall behind when concepts are added or removed. `anchorwatch upkeep` compares the expected link set in each directory against its `index.md` and raises `INDEX DRIFT` when they disagree.

In `--apply` mode:
- **Prose-free indexes** (containing only frontmatter, `#` headings, and `* [...]` / `- [...]` bullets) are regenerated deterministically, preserving any root `index.md` frontmatter block byte for byte (including CRLF endings).
- **Hand-written prose indexes** are left untouched (`hand_written_prose = true`), ensuring `anchorwatch` never clobbers editorial writing.
- **Asset-only indexes** (directories holding zero concepts) are reported but never overwritten with an empty concept list.

## Type-stripping guard

Migrations write `.recension/state.json` mapping every migrated concept path to its declared `type`. If an editor or tool accidentally removes the `type:` key while leaving the YAML frontmatter block intact, `anchorwatch upkeep` raises `TYPE MISSING` and, in `--apply` mode, restores `type: <recorded_type>` into the frontmatter block and logs the repair. Files whose entire frontmatter block was removed are queued for a reviewer (person or agent) rather than guessed.

## Claim registry checks

If a bundle carries a single generated claim registry JSON (`{ "claims": [{ "id", "concept", "supersedes"? }] }`), `anchorwatch` verifies every entry against the current bundle and raises `REGISTRY DRIFT` for duplicate IDs, dangling concept paths, or dangling supersession edges. Multiple candidates or near-miss shapes are surfaced explicitly in pass notes rather than guessed.
