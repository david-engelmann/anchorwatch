#!/bin/sh
# Run one dry-run upkeep pass over the example bundle in
# examples/bundle at a pinned date. A dry run writes nothing.
# Run from the repository root.
set -u
cargo build --locked --quiet -p anchorwatch-cli || exit 2
echo "$ anchorwatch upkeep --bundle examples/bundle --as-of 2026-11-24T00:00:00Z --format md"
target/debug/anchorwatch upkeep --bundle examples/bundle --as-of 2026-11-24T00:00:00Z --format md
echo "exit $?"
