# OKF Migration & The Loss Ledger

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="media/drift-and-migration-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="media/drift-and-migration-light.svg">
  <img alt="anchorwatch semantic drift and profile migration" src="media/drift-and-migration-dark.svg" width="100%">
</picture>

`anchorwatch migrate` converts existing knowledge trees into OKF v0.3 bundles accompanied by `LOSS-LEDGER.md`, `loss-ledger.json`, and `.recension/state.json`.

## Five profiles

| Profile | Source shape | Key mappings & provenance |
| --- | --- | --- |
| `notion` | Notion API JSON (pages, blocks, database rows) | Page & block IDs stored in `sources` + `[^b-...]` citations; maps `Owner`, `Last checked`, `Status`, `Tags`; unmapped properties kept as `x-notion-*`. |
| `linear-docs` | Linear Documents JSON (`documents` / `nodes` / GraphQL) | Document URI stored in `sources` + `[^doc-...]` citation; maps `owner`, `lastChecked`, `status`, `labels`; keeps `x-linear-*`. |
| `repo-docs` | Repository Markdown docs tree | SHA-256 digest of each source file recorded in `sources` + `[^src]`; maps `owner`, `last_checked`, `status`, `title`, `tags`; keeps `x-repo-*`. |
| `claude-memory` | Agent-runtime memory tree | Splits `MEMORY.md` and daily logs at `## ` headings; maps people/group pages. |
| `okf-native` | Existing OKF v0.1/v0.2/v0.3 bundle | Rewrites bare root-relative v0.1/v0.2 paths to leading-slash v0.3 targets; preserves v0.3 spans, assets, and log history. |

## Honesty gate, load-bearing gate & fail-closed versions

- **Reconciliation**: every construct class found by the profile must appear in the shipped ledger.
- **Honesty gate**: a ledger claiming every construct was `Mapped` (zero loss) fails visibly with exit `1`.
- **Load-bearing gate**: any construct marked `load_bearing: true` with disposition `Lost` fails visibly with exit `1`.
- **Unknown OKF versions**: any bundle declaring `okf_version > 0.3` fails closed before writing anything with `UNSUPPORTED_OKF_VERSION` (`exit 2`).
