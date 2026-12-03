#!/bin/sh
# Three upkeep passes over a copy of examples/bundle. A dry run twice at
# the same pinned date gives byte identical reports. An applied pass writes
# the queue, the pass state and a log entry. The owner then adds a concept,
# the next pass finds the indexes drifted and regenerates them, and the pass
# after that closes those items on evidence. Run from the repository root
# with
#
#     sh examples/upkeep-apply.sh
#
# Works only on a copy in a temporary directory. The output captured from a
# real run is committed beside this script as upkeep-apply.out.
set -u
cargo build --locked --quiet -p anchorwatch-cli || exit 2
bin="${CARGO_TARGET_DIR:-$(pwd)/target}/debug/anchorwatch"
case "$bin" in /*) ;; *) bin="$(pwd)/$bin" ;; esac
root="$(pwd)"
tmp="$(mktemp -d)"
cp -R examples/bundle "$tmp/bundle"
cd "$tmp" || exit 2

echo '$ anchorwatch upkeep --bundle bundle --as-of 2026-11-24T00:00:00Z --format md > first.md'
"$bin" upkeep --bundle bundle --as-of 2026-11-24T00:00:00Z --format md > first.md
echo "exit $?"
echo '$ anchorwatch upkeep --bundle bundle --as-of 2026-11-24T00:00:00Z --format md > second.md'
"$bin" upkeep --bundle bundle --as-of 2026-11-24T00:00:00Z --format md > second.md
echo "exit $?"
echo '$ cmp first.md second.md && echo "the two dry run reports are byte identical"'
cmp first.md second.md && echo "the two dry run reports are byte identical"
echo

echo '$ anchorwatch upkeep --bundle bundle --as-of 2026-11-24T00:00:00Z --apply --format md'
"$bin" upkeep --bundle bundle --as-of 2026-11-24T00:00:00Z --apply --format md
echo "exit $?"
echo '$ find bundle -type f | sort'
find bundle -type f | sort
echo

echo '$ cat > bundle/concepts/escalation.md'
cat > bundle/concepts/escalation.md <<'MD'
---
type: Note
title: "Escalation path"
stale_after: 2027-06-01
---
Escalate unresolved tickets to the on call lead.
MD
echo '$ anchorwatch upkeep --bundle bundle --as-of 2026-11-30T00:00:00Z --apply --format md'
"$bin" upkeep --bundle bundle --as-of 2026-11-30T00:00:00Z --apply --format md
echo "exit $?"
echo

echo '$ anchorwatch upkeep --bundle bundle --as-of 2026-12-01T00:00:00Z --apply --format md'
"$bin" upkeep --bundle bundle --as-of 2026-12-01T00:00:00Z --apply --format md
echo "exit $?"
echo '$ cat bundle/log.md'
cat bundle/log.md

cd "$root" && rm -rf "$tmp"
