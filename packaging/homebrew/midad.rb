# Homebrew formula for midad.
#
# This is a copy of `Formula/midad.rb` in midadlang/homebrew-tap, the tap
# `brew install midadlang/tap/midad` reads. Update both together: the version from
# the tag (`v0.2.1` -> "0.2.1"), and each sha256 from the `.sha256` file the
# release workflow uploads next to its archive.
class Midad < Formula
  desc "A Markdown file that runs"
  homepage "https://github.com/midadlang/midad"
  version "0.2.7"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-aarch64-apple-darwin.tar.gz"
      sha256 "5f53d4ad2080d4ecd6e68393744df2ccb238e9e466b7f5459f3230a7d4159bfd"
    end
    on_intel do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-x86_64-apple-darwin.tar.gz"
      sha256 "1a45b3d746360d5d29a4f6cb93e4898d551ec036aeab2bd04f00a0c3652c66f8"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "58a950a86a0f93ac0ebe0e4c52c3586e73f5d892e468ed57f589b085de1a0cab"
    end
    on_intel do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "f50bc62102a6234ba2c2440e056a6f16e6fe42bb65c61a9af10a6c44fb13143c"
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
