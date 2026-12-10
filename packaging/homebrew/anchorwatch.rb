class Anchorwatch < Formula
  desc "Deterministic upkeep engine for OKF v0.3 knowledge bundles and semantic layer drift checks"
  homepage "https://david-engelmann.github.io/anchorwatch/"
  version "0.1.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/anchorwatch/releases/download/v0.1.0/anchorwatch-v0.1.0-aarch64-apple-darwin.tar.gz"
      sha256 "6282569d5c49bf83297d213532c2a6c3ab8e250b6539159f959f078f18df472d"
    else
      url "https://github.com/david-engelmann/anchorwatch/releases/download/v0.1.0/anchorwatch-v0.1.0-x86_64-apple-darwin.tar.gz"
      sha256 "a11e847fb5e7ea07fa6caf7a840810da56371f367f2c6acfe74c0ed7d824ffc1"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/anchorwatch/releases/download/v0.1.0/anchorwatch-v0.1.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "0efe7c009ad6309c9b1aa738d8d30349619ef58f42494896a4cab52505d58841"
    else
      url "https://github.com/david-engelmann/anchorwatch/releases/download/v0.1.0/anchorwatch-v0.1.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "94c9618bb93496f4258cf3c3c6863774213dc66d7073fb4712194d373b019cd5"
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
