class RustIdm < Formula
  desc "High-speed multi-threaded download manager & BitTorrent client in Rust"
  homepage "https://github.com/houssem2055/rust-idm"
  version "0.3.2"
  license "MIT"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/houssem2055/rust-idm/releases/download/v0.3.2/rust-idm-macos-apple-silicon.zip"
      sha256 "REPLACE_WITH_ARM64_SHA256"
    else
      url "https://github.com/houssem2055/rust-idm/releases/download/v0.3.2/rust-idm-macos-intel.zip"
      sha256 "REPLACE_WITH_X64_SHA256"
    end
  end

  def install
    bin.install "rust-idm"
    bin.install "rust-idm-cli"
    bin.install "rust-idm-mcp"
  end

  test do
    system "#{bin}/rust-idm-cli", "--help"
  end
end
