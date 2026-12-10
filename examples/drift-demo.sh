#!/bin/sh
# Check the dbt semantic manifest in examples/drift against a live
# schema export that dropped one column and renamed another, apply
# the check, then check again against a fixed export and watch both
# items close. State is kept in a temporary directory.
# Run from the repository root.
set -u
state="$(mktemp -d)"

echo "$ anchorwatch drift --definitions examples/drift/manifest.json --live examples/drift/live-drifted.json --state STATE --as-of 2026-11-24T00:00:00Z --apply --format md"
cargo run --locked --quiet -p anchorwatch-cli -- drift --definitions examples/drift/manifest.json --live examples/drift/live-drifted.json \
  --state "$state" --as-of 2026-11-24T00:00:00Z --apply --format md
echo "exit $?"

echo "$ anchorwatch drift --definitions examples/drift/manifest.json --live examples/drift/live-fixed.json --state STATE --as-of 2026-11-25T00:00:00Z --apply --format md"
cargo run --locked --quiet -p anchorwatch-cli -- drift --definitions examples/drift/manifest.json --live examples/drift/live-fixed.json \
  --state "$state" --as-of 2026-11-25T00:00:00Z --apply --format md
echo "exit $?"

rm -rf "$state"
