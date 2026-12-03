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
    target/release/mdx build examples/greeter.md --native greet -o greeter-native
    target/release/mdx fmt examples/greeter.md
    cargo test

Status: early (0.1). Two execution paths: a tree-walking interpreter (full
language) and a Cranelift native compiler (scalar subset: number, float,
boolean, string, void) with JIT and AOT standalone executables. Strings are
reference counted. See docs/getting-started.md to write your first program,
docs/vps-deploy.md to run a routed site on a server, docs/friction-log.md for
what still gets in the way, SPEC.md section 7 for what is and is not met, BENCHMARKS.md for measured
numbers, and eval/ for the LLM-friendliness harness (no LLM results exist yet).
