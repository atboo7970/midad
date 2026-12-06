# Homebrew formula for midad.
#
# This is a copy of `Formula/midad.rb` in mdexec/homebrew-tap, the tap
# `brew install mdexec/tap/midad` reads. Update both together: the version from
# the tag (`v0.2.0` -> "0.2.0"), and each sha256 from the `.sha256` file the
# release workflow uploads next to its archive.
class Midad < Formula
  desc "A Markdown file that runs"
  homepage "https://github.com/mdexec/midad"
  version "0.2.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/mdexec/midad/releases/download/v#{version}/midad-aarch64-apple-darwin.tar.gz"
      sha256 "62087407eb9d794437a25aa5ecded248dccefd67fd398f95c1b1337c2081e1ec"
    end
    on_intel do
      url "https://github.com/mdexec/midad/releases/download/v#{version}/midad-x86_64-apple-darwin.tar.gz"
      sha256 "f4d5749b7cdd18ca492cfb54d042ab896d4ed695f6928a84b5a2e808fb4fc645"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/mdexec/midad/releases/download/v#{version}/midad-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "2a7063e3c60f78dd4f1e273166f8068e0f52c5af2aa59dfd3c465325f79bd1ed"
    end
    on_intel do
      url "https://github.com/mdexec/midad/releases/download/v#{version}/midad-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "226e7451699eb9bfb206bff6064a61a9c0708095933e075142086e318d3367c8"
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
