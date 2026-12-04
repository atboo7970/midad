# Homebrew formula for midad - a template, not a working formula.
#
# `url` and `sha256` are values only a release produces, and there is no release
# yet. When there is one:
#
#   1. take the version from the tag (`v0.1.0` -> "0.1.0"),
#   2. take the sha256 from the `.sha256` file the release workflow uploads for
#      each platform,
#   3. copy this file into a tap repository (`homebrew-midad`), which is a new
#      repository and therefore a decision, not a step.
#
# Until then `brew install` cannot use it, and this comment is the reason.
class Midad < Formula
  desc "A Markdown file that runs"
  homepage "https://github.com/mdexec/midad"
  version "0.1.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/mdexec/midad/releases/download/v#{version}/midad-aarch64-apple-darwin.tar.gz"
      sha256 "FILL_FROM_THE_RELEASE"
    end
    on_intel do
      url "https://github.com/mdexec/midad/releases/download/v#{version}/midad-x86_64-apple-darwin.tar.gz"
      sha256 "FILL_FROM_THE_RELEASE"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/mdexec/midad/releases/download/v#{version}/midad-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "FILL_FROM_THE_RELEASE"
    end
    on_intel do
      url "https://github.com/mdexec/midad/releases/download/v#{version}/midad-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "FILL_FROM_THE_RELEASE"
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
