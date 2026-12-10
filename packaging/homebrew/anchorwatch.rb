class Anchorwatch < Formula
  desc "Deterministic upkeep engine for OKF v0.3 knowledge bundles and semantic layer drift checks"
  homepage "https://david-engelmann.github.io/anchorwatch/"
  version "0.1.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/anchorwatch/releases/download/v0.1.0/anchorwatch-v0.1.0-aarch64-apple-darwin.tar.gz"
      sha256 "PENDING_V0_1_0_RELEASE_SHA256"
    else
      url "https://github.com/david-engelmann/anchorwatch/releases/download/v0.1.0/anchorwatch-v0.1.0-x86_64-apple-darwin.tar.gz"
      sha256 "PENDING_V0_1_0_RELEASE_SHA256"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/anchorwatch/releases/download/v0.1.0/anchorwatch-v0.1.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "PENDING_V0_1_0_RELEASE_SHA256"
    else
      url "https://github.com/david-engelmann/anchorwatch/releases/download/v0.1.0/anchorwatch-v0.1.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "PENDING_V0_1_0_RELEASE_SHA256"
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
