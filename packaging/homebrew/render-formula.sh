#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 2 ]]; then
  echo "usage: $0 <version> <sha256sums-file>" >&2
  exit 1
fi

VERSION="${1#v}"
SUMS_FILE="$2"

lookup_sha() {
  local target="$1"
  local archive="anchorwatch-v${VERSION}-${target}.tar.gz"
  local digest
  digest="$(awk -v file="$archive" '{ sub(/\r$/, ""); if ($2 == file || $2 == ("*" file) || $2 == ("./" file)) { print $1; exit } }' "$SUMS_FILE")"
  if [[ -z "$digest" ]]; then
    echo "error: missing SHA256 for $archive in $SUMS_FILE" >&2
    exit 1
  fi
  printf '%s' "$digest"
}

SHA_MAC_ARM="$(lookup_sha aarch64-apple-darwin)"
SHA_MAC_X64="$(lookup_sha x86_64-apple-darwin)"
SHA_LINUX_ARM="$(lookup_sha aarch64-unknown-linux-gnu)"
SHA_LINUX_X64="$(lookup_sha x86_64-unknown-linux-gnu)"

cat <<EOF
class Anchorwatch < Formula
  desc "Deterministic upkeep engine for OKF v0.3 knowledge bundles and semantic layer drift checks"
  homepage "https://david-engelmann.github.io/anchorwatch/"
  version "${VERSION}"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/anchorwatch/releases/download/v${VERSION}/anchorwatch-v${VERSION}-aarch64-apple-darwin.tar.gz"
      sha256 "${SHA_MAC_ARM}"
    else
      url "https://github.com/david-engelmann/anchorwatch/releases/download/v${VERSION}/anchorwatch-v${VERSION}-x86_64-apple-darwin.tar.gz"
      sha256 "${SHA_MAC_X64}"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/anchorwatch/releases/download/v${VERSION}/anchorwatch-v${VERSION}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "${SHA_LINUX_ARM}"
    else
      url "https://github.com/david-engelmann/anchorwatch/releases/download/v${VERSION}/anchorwatch-v${VERSION}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "${SHA_LINUX_X64}"
    end
  end

  def install
    if File.exist?("anchorwatch")
      bin.install "anchorwatch"
    else
      bin.install Dir["anchorwatch-v#{version}-*/anchorwatch"].first
    end
  end

  test do
    assert_match "anchorwatch #{version}", shell_output("#{bin}/anchorwatch --version")
  end
end
EOF
