<picture>
  <source media="(prefers-color-scheme: dark)" srcset="media/anchorwatch-lockup-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="media/anchorwatch-lockup-light.svg">
  <img alt="anchorwatch lockup" src="media/anchorwatch-lockup-dark.svg" width="100%">
</picture>

# Overview & Why Anchorwatch

A knowledge bundle starts out accurate and then quietly decays. Review dates pass without anyone looking, verification events predate recent edits, supersession pointers go dangling, directory indexes drift out of sync with new files, and semantic-layer metrics point at warehouse columns that were renamed or dropped weeks ago. None of those failures break a Markdown build or a JSON linter.

`anchorwatch` is a deterministic upkeep engine for **Open Knowledge Format (OKF v0.3)** bundles and exported semantic-layer definitions.

## Design principles

1. **Deterministic by construction**: Given the same bundle (or exported semantic snapshots), the same pinned `--as-of` instant, and the same auditor, `anchorwatch` produces byte-identical JSON, Markdown, and SARIF reports.
2. **Mechanical upkeep, never judgment**: The engine follows a strict Never List. It never edits concept prose, never stamps verification events, never invents review dates, never chooses supersession targets, and never deletes files.
3. **Versioned queue for reviewers (person or agent)**: Every actionable condition lands in `.recension/queue.json` (`schema_version = "1"`) with a stable `qi-*` item ID, `concept_id`, `source_path`, `source_hash`, and evidence.
4. **Zero warehouse credentials**: Semantic-layer drift checks compare exported definition files against exported live schema JSON offline.
5. **Fail closed on unknown versions**: Bundles declaring `okf_version > 0.3` fail closed with `UNSUPPORTED_OKF_VERSION` (`exit 2`).

## Interactive WASM Workbench

Try the real Rust upkeep engine, time-travel `--as-of` decay, multi-pass index auto-healing, and semantic drift checks directly in your browser at [playground/](playground/).

## Live terminal walkthrough

![anchorwatch CLI walkthrough](media/demo.gif)
