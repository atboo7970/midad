# Homebrew formula for midad.
#
# This is a copy of `Formula/midad.rb` in midadlang/homebrew-tap, the tap
# `brew install midadlang/tap/midad` reads. Update both together: the version from
# the tag (`v0.2.1` -> "0.2.1"), and each sha256 from the `.sha256` file the
# release workflow uploads next to its archive.
class Midad < Formula
  desc "A Markdown file that runs"
  homepage "https://github.com/midadlang/midad"
  version "0.2.4"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-aarch64-apple-darwin.tar.gz"
      sha256 "73571a0518e78dea6e6e15bf1625ec98208ad24adc78ee590f39cf10d459eb28"
    end
    on_intel do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-x86_64-apple-darwin.tar.gz"
      sha256 "d863fbbd1572e2c2b73e606830fc4c6ab054b9c8513e984af77c635345e65629"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "6c42e62bef83b770a7c38ee1dbcc17f04a5c4e74ec069f134fb72fe98b1374fe"
    end
    on_intel do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "451380fc0b5b10394687cb4f9281a35e654ba293f2556d730d1276ad41e4524c"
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
