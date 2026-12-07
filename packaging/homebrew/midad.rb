# Homebrew formula for midad.
#
# This is a copy of `Formula/midad.rb` in midadlang/homebrew-tap, the tap
# `brew install midadlang/tap/midad` reads. Update both together: the version from
# the tag (`v0.2.1` -> "0.2.1"), and each sha256 from the `.sha256` file the
# release workflow uploads next to its archive.
class Midad < Formula
  desc "A Markdown file that runs"
  homepage "https://github.com/midadlang/midad"
  version "0.5.1"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-aarch64-apple-darwin.tar.gz"
      sha256 "9bee52f71705c600aa65faeab60dd8407687df8df4fd35521ad9428afad5d0e5"
    end
    on_intel do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-x86_64-apple-darwin.tar.gz"
      sha256 "f06c68163bfcfa0ac0d4858b1579e3c9e312f610b5b8fb76972c0609c2f15da7"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "5b2381b5fe2d251caa8da3524c74fd5a844f2203b4d8ebb9433b2b5af5ecf117"
    end
    on_intel do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "3601cb8b4dfb20e20bdaf6f312b5563a00457371fa8997e1fe29b8b4721caf73"
    end
  end

  def install
    # The binary looks for libmidad_rt.a next to itself before anywhere else,
    # and the Cranelift whole-program build links against it. Both live in
    # libexec, with the command a symlink from bin, so the archive is beside the
    # binary that searches for it and bin stays binaries only.
    libexec.install "midad"
    libexec.install "libmidad_rt.a"
    bin.install_symlink libexec/"midad"
  end

  test do
    assert_match "midad", shell_output("#{bin}/midad --version")
    system "#{bin}/midad", "new", "brewtest"
    system "#{bin}/midad", "check", "brewtest/main.md"
    # A whole-program native build links the runtime archive, so this fails if
    # the archive did not land beside the binary. The scaffolded program serves,
    # and a whole-program build cannot serve, so this compiles a small program
    # that only computes.
    (testpath/"plain.md").write <<~MD
      ---
      midad: "0.1"
      module: plain
      entry: main
      ---
      ```fn
      function main() {
        print("ok");
      }
      ```
    MD
    system "#{bin}/midad", "build", "plain.md", "--native-all", "--backend", "cranelift", "-o", "plain-bin"
    assert_match "ok", shell_output("./plain-bin")
  end
end
