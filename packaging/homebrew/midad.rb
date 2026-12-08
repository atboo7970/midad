# Homebrew formula for midad.
#
# This is a copy of `Formula/midad.rb` in midadlang/homebrew-tap, the tap
# `brew install midadlang/tap/midad` reads. Update both together: the version from
# the tag (`v0.2.1` -> "0.2.1"), and each sha256 from the `.sha256` file the
# release workflow uploads next to its archive.
class Midad < Formula
  desc "A Markdown file that runs"
  homepage "https://github.com/midadlang/midad"
  version "0.7.0"
  license "MIT"

  on_macos do
    # No arm64 archive in this release: no Apple-silicon runner was ever assigned
    # (see the note in .github/workflows/release.yml). A url here would 404 on every
    # Apple-silicon machine, so the block is absent rather than pointing at nothing.
    on_intel do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-x86_64-apple-darwin.tar.gz"
      sha256 "db6356d6be93f5a621a7d661c2a784cb83e578a46f39ed735e926e756c91667c"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "23c8b15290053dafcf0be814e9d2bcc8a4c9e7263bd8770c5ea42015765dad35"
    end
    on_intel do
      url "https://github.com/midadlang/midad/releases/download/v#{version}/midad-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "a542b9dcce55b2604713cffbc2dd4f12640174aacabefa9e0a42e41771736ca8"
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
