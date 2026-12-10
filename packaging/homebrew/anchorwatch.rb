class Anchorwatch < Formula
  desc "Deterministic upkeep engine for OKF v0.3 knowledge bundles and semantic layer drift checks"
  homepage "https://david-engelmann.github.io/anchorwatch/"
  version "0.1.1"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/anchorwatch/releases/download/v0.1.1/anchorwatch-v0.1.1-aarch64-apple-darwin.tar.gz"
      sha256 "f64efe153660a7563afed47ea7506781bceba4486be00ffec43019776fa2c826"
    else
      url "https://github.com/david-engelmann/anchorwatch/releases/download/v0.1.1/anchorwatch-v0.1.1-x86_64-apple-darwin.tar.gz"
      sha256 "ebb164727691b93c58fda6ba9892b3218f749912d6ab7477034592593718cd11"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/anchorwatch/releases/download/v0.1.1/anchorwatch-v0.1.1-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "c8540565e740219379d4ceaf373476c5b6d24cc27aac8c024758cb78de2c3a3d"
    else
      url "https://github.com/david-engelmann/anchorwatch/releases/download/v0.1.1/anchorwatch-v0.1.1-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "a1c76fac87939ba71d761a5bc2377970affeaf7548b3e1f24b4ae5e8dbe27878"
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
