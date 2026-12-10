#!/bin/sh
# Verify version parity across all anchorwatch release surfaces.
set -eu

CHECK_ONLY=0
if [ "${1:-}" = "--check" ]; then
  CHECK_ONLY=1
fi

CORE_VER="$(grep -m1 '^version = ' crates/anchorwatch-core/Cargo.toml | cut -d'"' -f2)"
CLI_VER="$(grep -m1 '^version = ' crates/anchorwatch-cli/Cargo.toml | cut -d'"' -f2)"

if [ "$CORE_VER" != "$CLI_VER" ]; then
  echo "error: crate version mismatch: core=$CORE_VER cli=$CLI_VER" >&2
  exit 1
fi

check_contains() {
  file="$1"
  needle="$2"
  if [ -f "$file" ] && ! grep -qF "$needle" "$file"; then
    echo "error: $file missing expected version string '$needle'" >&2
    exit 1
  fi
}

check_contains "install.sh" "VERSION=\"v${CORE_VER}\""
check_contains "install.ps1" "\$Version = \"v${CORE_VER}\""
check_contains "action.yml" "default: \"${CORE_VER}\""
check_contains "CHANGELOG.md" "## [${CORE_VER}]"
check_contains "CITATION.cff" "version: ${CORE_VER}"
check_contains ".claude-plugin/plugin.json" "\"version\": \"${CORE_VER}\""
check_contains ".codex-plugin/plugin.json" "\"version\": \"${CORE_VER}\""
check_contains ".cursor-plugin/plugin.json" "\"version\": \"${CORE_VER}\""
check_contains "gemini-extension.json" "\"version\": \"${CORE_VER}\""
check_contains "scripts/media/render_assets.py" "VERSION = \"${CORE_VER}\""

echo "release parity ok: v${CORE_VER}"
if [ "$CHECK_ONLY" -eq 1 ]; then
  exit 0
fi
