<p align="center"><img src="assets/mdx-logo-512.png" width="160" alt="mdx logo"></p>

# mdx

Markdown as source code. A `.md` file with `mdx` frontmatter is a program:
state, functions, HTTP routes and CLI commands live in fenced blocks, prose
stays documentation.

    cargo build --release
    target/release/mdx check examples/todo_api.md
    target/release/mdx run examples/todo_api.md        # REST API on 127.0.0.1:8787
    target/release/mdx run examples/greeter.md
    target/release/mdx build examples/greeter.md -o greeter
    target/release/mdx fmt examples/greeter.md
    cargo test

Status: early (0.1). A tree-walking interpreter; see SPEC.md section 7 for what
is and is not met, BENCHMARKS.md for measured numbers, and eval/ for the
LLM-friendliness harness (no LLM results exist yet).
