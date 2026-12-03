# Getting started with mdx

An mdx program is a Markdown file. Prose is documentation; fenced blocks are
code. A file only runs when its frontmatter says `mdx: "0.1"` — a plain note
never executes.

## Your first program

Save this as `hello.md`:

    ---
    mdx: "0.1"
    module: hello
    ---

    # Hello

    ```fn
    function greet(name: string): string {
      return "hello, " + name + "!";
    }
    ```

    ```exec
    print(greet("world"));
    ```

Run it with the interpreter:

    mdx run hello.md

Compile `greet` to a native executable:

    mdx build hello.md --native greet -o greet
    ./ greet mdx        # prints: hello, mdx!

## The language today

- Types: `number` (64-bit integer), `float`, `boolean`, `string`, `void`.
  No implicit conversion between `number` and `float`.
- `const` / `let` (TypeScript semantics: const bindings cannot be reassigned),
  `set`, `if`/`else`, `while`, early `return`.
- Strings: `"a" + "b"` concat, `==` / `!=`, `len(s)`. Memory is reference
  counted; loops that build strings do not leak.
- Functions call each other; conditions must be `boolean`.
- The interpreter also has lists, maps and more builtins (`push`, `at`,
  `get`, `put`, `keys`, `json.parse`, ...); the native compiler covers the
  scalar subset above and rejects anything outside it.

## Stdlib (files, http, json)

Available in both the interpreter and native builds:

    const ok = write_file("out.txt", "some text");   // boolean
    const text = read_file("out.txt");               // string
    const body = http_get("https://example.com");    // string (via curl, 30s cap)
    const name = json_get(body, "title");            // top-level key as string

v1 error model: failures return `""` / `false`. Proper `Result<T, E>` error
handling is planned but not implemented yet — check for empty results where
it matters.

## CLI

    mdx check file.md              # type-check and lint
    mdx run file.md                # run the exec block (and serve routes, if any)
    mdx run file.md <command>      # run a ```command block
    mdx build file.md -o app       # bundle interpreter + source into one file
    mdx build file.md --native f -o app   # AOT-compile function f to machine code
    mdx fmt file.md                # format in place

## Honest limits (as of Dec 3, 2026)

- No `Result`/`Option` yet; there is also no `null` in the language.
- Native compilation covers the scalar subset only. Lists, maps, routes and
  commands still need the interpreter (`mdx run` / bundled builds).
- `http_get` shells out to `curl`; native executables need curl installed.
- `json_get` reads top-level keys only (no nesting, no arrays yet).
- Integer division by zero traps the native path (the interpreter reports a
  proper error).
- Benchmarks live in BENCHMARKS.md; everything claimed there was measured on
  this machine, nothing extrapolated.
