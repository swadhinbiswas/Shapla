# Homebrew formula template. Replace `url` and `sha256` with a release tarball.
class Shapla < Formula
  desc "Bangladesh intelligence terminal for markets, FX, macro and geography"
  homepage "https://github.com/shapla-terminal/shapla"
  version "0.1.0"
  url "https://github.com/shapla-terminal/shapla/archive/refs/tags/v0.1.0.tar.gz"
  sha256 "REPLACE_WITH_RELEASE_SHA256"
  license "MIT"

  depends_on "rust" => :build
  depends_on "pkg-config" => :build

  def install
    system "cargo", "build", "--release", "--workspace"
    bin.install "target/release/shapla-app" => "shapla"
    doc.install "README.md", "docs"
  end

  test do
    assert_match "Bangladesh", shell_output("#{bin}/shapla --help")
  end
end
