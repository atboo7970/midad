# Homebrew formula for midad.
#
# This is a copy of `Formula/midad.rb` in mdexec/homebrew-tap, the tap
# `brew install mdexec/tap/midad` reads. Update both together: the version from
# the tag (`v0.2.1` -> "0.2.1"), and each sha256 from the `.sha256` file the
# release workflow uploads next to its archive.
class Midad < Formula
  desc "A Markdown file that runs"
  homepage "https://github.com/mdexec/midad"
  version "0.2.1"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/mdexec/midad/releases/download/v#{version}/midad-aarch64-apple-darwin.tar.gz"
      sha256 "6b8f41c5d3aca13fd32c88d9b0c60eaa3d90175104a2c71ab8132a5e62f44997"
    end
    on_intel do
      url "https://github.com/mdexec/midad/releases/download/v#{version}/midad-x86_64-apple-darwin.tar.gz"
      sha256 "837f412ea5a76439dd77bec5ef1e3d5a7237fee821285e487ac6985595d9ea16"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/mdexec/midad/releases/download/v#{version}/midad-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "1f3218eece110014a1d375d726549cc8a2fd0094d788ca0053c439e136a5c488"
    end
    on_intel do
      url "https://github.com/mdexec/midad/releases/download/v#{version}/midad-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "9aafeec894dfe50f99dd4d4d5dc6c8a015026fb6785cf5082dd9180b225938b2"
    end
  end

  def install
    bin.install "midad"
  end

  test do
    assert_match "midad", shell_output("#{bin}/midad --version")
    system "#{bin}/midad", "new", "brewtest"
    system "#{bin}/midad", "check", "brewtest/main.md"
  end
end
