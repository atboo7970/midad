# Homebrew formula for midad.
#
# This is a copy of `Formula/midad.rb` in midadlang/homebrew-tap, the tap
# `brew install midadlang/tap/midad` reads. Update both together: the version from
# the tag (`v0.2.1` -> "0.2.1"), and each sha256 from the `.sha256` file the
# release workflow uploads next to its archive.
class Midad < Formula
  desc "A Markdown file that runs"
  homepage "https://github.com/midadlang/midad"
  version "0.4.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-aarch64-apple-darwin.tar.gz"
      sha256 "dcc20ecdb0a51a96eb58fc6ea6538d4585cb94d650e252b47319c30b04de0bd5"
    end
    on_intel do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-x86_64-apple-darwin.tar.gz"
      sha256 "ad4377208588145d2a93589b0e5af90e33acaed592bc70647a303dde03ca4fff"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "175f0134dd63710b41efaae5827d28611742148ecc2502161eae5a88db2f671f"
    end
    on_intel do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "f24a3c5a3ec0ef14fe1e2f777ff2578b74f518de6eb1c8b29179960a733dd5df"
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
