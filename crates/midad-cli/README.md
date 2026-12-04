# midad

midad is a programming language whose source files are Markdown. A `.md` file with an
`midad:` header is a program: the prose is documentation, and fenced blocks are code.
This crate is the `midad` command line: `check`, `run`, `build`, `fmt`, `vendor`, `new`.

    cargo install midad
    midad new demo && midad run demo/main.md

Native executables: the C backend needs a C compiler (`cc`). The Cranelift backend links
`libmidad_rt.a`, which `cargo install` does not place next to the binary; build it with
`cargo build --release -p midad-rt` in a checkout and point `MIDAD_RT_A` at it, or use the
release archives, which ship it.

Status, measured numbers and what does not work yet: https://github.com/mdexec/midad
Site: https://mdexec.github.io/midad/ . MIT licensed.
