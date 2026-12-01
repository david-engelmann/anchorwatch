#!/bin/sh
# Run one dry-run upkeep pass over the example bundle in
# examples/bundle at a pinned date. A dry run writes nothing.
# Run from the repository root.
set -u
echo "$ anchorwatch upkeep --bundle examples/bundle --as-of 2026-11-24T00:00:00Z --format md"
cargo run --locked --quiet -p anchorwatch-cli -- upkeep --bundle examples/bundle --as-of 2026-11-24T00:00:00Z --format md
echo "exit $?"
