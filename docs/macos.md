# Install and run midad on macOS

**Not tested on a Mac.** Everything here is written from the build as it exists
in this repository and from what the toolchain documents; no part of it has been
run on macOS. The list at the end says exactly what is unverified, so you can
tell a real problem from an untested path.

## One command

```
git clone https://github.com/midadlang/midad.git && cd midad && sh install.sh
```

`install.sh` builds the release binary, copies it to `~/.local/bin/midad`, runs
`midad --version` to prove the copy works, and tells you the one `export PATH`
line if that directory is not already on your path. `PREFIX=/usr/local sh
install.sh` installs somewhere else. It needs Rust and the Xcode Command Line
Tools first (below); it does not install either for you.

The script is verified on Linux (same POSIX `sh`, same steps). The parts that
are macOS-specific are the paths and the toolchain, not the script.

## What you need

1. **Xcode Command Line Tools** (gives you `cc`, which is Apple clang):
   `xcode-select --install`
2. **Rust**, from rustup: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
   then `source "$HOME/.cargo/env"`. Stable Rust is enough; the toolchain file
   in the repo pins the version this was built with.
3. Nothing else. No Node, no Go, no C libraries to install. The C backend only
   needs the `cc` from step 1.

## Build from source

```
git clone https://github.com/midadlang/midad.git
cd midad
cargo build --release
```

The binary is `target/release/midad`. Put it on your path:

```
export PATH="$PWD/target/release:$PATH"
```

## One command to see it work

```
printf -- '---\nmdx: "0.1"\nmodule: hello\n---\n\n# hello\n\n```exec\nprint("hello from midad");\n```\n' > hello.md && midad run hello.md
```

It prints `hello from midad`. (The heredoc-free one-liner is there because the
program is Markdown and the fenced block inside it is easy to mangle by hand.)

## Check that the C backend works with Apple's cc

The C backend compiles the program to C and calls `cc -O2 -fno-math-errno
-pthread`. On macOS `cc` is clang, which accepts all of those. To prove it on
your machine rather than take my word for it:

```
midad build examples/inventory/report.md --native-all -o /tmp/report && /tmp/report
```

It must print the same seven lines as `midad run examples/inventory/report.md`.
If the two differ, that is a bug worth reporting; if the build fails, the error
says whether `cc` or the code was at fault.

`par` loops use pthreads, which macOS has, so the same check covers them:

```
midad build bench/workloads/heavy_par.md --native-all -o /tmp/hp && MIDAD_THREADS=4 /tmp/hp
```

On an Apple-silicon Mac that last one is the first real multi-core measurement
this project would have. Nothing in this repository claims a speedup yet.

## Everyday commands

```
midad check program.md                 type-check and audit permissions
midad run program.md                   run it in the interpreter
midad build program.md --native-all -o prog    compile the whole program to a binary
midad fmt program.md                   format in place
```

## What is unverified on macOS

- That the build succeeds at all: no CI, no Mac, no cross-compile check.
- Apple clang's `-O2` output against the numbers in BENCHMARKS.md, which were
  measured with gcc on x86-64 Linux. Expect different code and different times.
- Apple silicon specifically: `-march=native` is not used anywhere, so the
  binary should be portable, but arm64 has never been built here.
- `sysconf(_SC_NPROCESSORS_ONLN)`, which `par` uses for its default thread
  count, is standard on macOS but unmeasured there.
- The HTTP server: `midad run program.md --listen 127.0.0.1:8080`. It uses Tokio,
  which supports macOS, but the server has not been run on one.
- `rustup`'s minimum version against this codebase.
- Any macOS-specific linking or dylib behaviour: the release binary links the
  system libc and pthreads and nothing else.

If something fails on your machine, the useful report is the command, the exact
output, and `cc --version` plus `rustc --version`.
