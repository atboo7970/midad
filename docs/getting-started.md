# Getting started with midad

An midad program is a Markdown file. Prose is documentation; fenced blocks are
code. A file only runs when its frontmatter says `midad: "0.1"` (the older
`mdx: "0.1"` spelling still works) — a plain note
never executes.

## Your first program

Save this as `hello.md`:

    ---
    midad: "0.1"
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

    midad run hello.md

Compile `greet` to a native executable:

    midad build hello.md --native greet -o greet
    ./ greet midad        # prints: hello, midad!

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

Available in both the interpreter and native builds. Every one of them needs its
capability granted in the frontmatter; without it `midad check` rejects the call
with `E0300`:

    ---
    midad: "0.1"
    module: files
    permissions:
      fs_read: ["data.json", "out.txt"]
      fs_write: ["out.txt"]
      net: ["https://example.com"]
    ---

A grant names an exact path. A call with a computed target (a path from a
function argument, say) needs the wildcard `"*"` granted explicitly, and the
runtime checks the target again on every call. A `net` grant names a scheme and
host (`https://example.com`) and covers every path under it; it does not cover
another host. Redirects are followed, so a granted host that redirects elsewhere
still reaches that other host (docs/REVIEW.md, H5).

    const ok = write_file("out.txt", "some text");   // boolean
    const text = read_file("out.txt");               // option (None on failure)
    const body = http_get("https://example.com");    // option (via curl, 30s cap)

    if let Some(doc) = read_file("data.json") {
      const name = unwrap_or(json_get(doc, "title"), "untitled");
      print(name);
    }

`read_file`, `http_get` and `json_get` return an `option`: `None` on failure,
`Some(value)` on success. Unwrap with `if let Some(x)` or `unwrap_or(o, default)`.

## CLI

    midad check file.md              # type-check and lint
    midad run file.md                # run the exec block (and serve routes, if any)
    midad run file.md <command>      # run a ```command block
    midad build file.md -o app       # bundle interpreter + source into one file
    midad build file.md --native f -o app   # AOT-compile function f to machine code
    midad fmt file.md                # format in place

## Options (v1, interpreter only)

`option` is a flat type (like `list`/`map`): `Some(x)` wraps a value, `None`
is the empty option.

    function pick(flag: boolean): option {
      if (flag) {
        return Some("midad");
      }
      return None;
    }

    const a = pick(true);
    print(str(is_some(a)));          // true
    print(unwrap_or(a, "default"));  // midad

Builtins: `Some(x)`, `is_some(o)`, `is_none(o)`, `unwrap_or(o, default)`,
plus `if let Some(x) = ... { } else { }` destructuring (works in the
interpreter and in native binaries for string options).
Still to come: the `?` propagation operator, non-string options in native
code, and `Result<T, E>` (see docs/option-result-design.md).

## Honest limits (as of Dec 3, 2026)

- Options, results, lists and maps all compile natively, including as
  function parameters and returns (see "Options in native builds").
- Err payloads can be strings, scalars, lists, maps or options in native
  builds, with the payload type inferred per function; conflicting payload
  types in one function keep it in the interpreter. A result argument whose
  Err payload type disagrees with the callee parameter's is refused at
  compile time rather than misread.
- Routes and commands still need the interpreter (`midad run` / bundled
  builds).
- `http_get` shells out to `curl`; native executables need curl installed.
- Integer division by zero traps the native path (the interpreter reports a
  proper error).
- Benchmarks live in BENCHMARKS.md; everything claimed there was measured on
  this machine, nothing extrapolated.

### Propagating None with `?`

Inside a function that returns an option, postfix `?` unwraps a `Some` or
returns `None` from the function immediately:

```fn
function load(path: string): string? {
  let text = read_file(path)?;
  return Some(text);
}
```

`?` works in both the interpreter and native builds.

### Results

Functions that can fail with a message return `result` and use `Ok(v)` /
`Err(e)`:

```fn
function divide(a: number, b: number): result {
  if (b == 0) {
    return Err("divide by zero");
  }
  return Ok(a / b);
}
```

Destructure with `if let Ok(v)` / `if let Err(e)`, test with `is_ok` /
`is_err`, default with `unwrap_or`, and propagate with `?` inside a
`result`-returning function. Results work in the interpreter and natively.

### Options in native builds

Native-compiled functions support options with scalar payloads: `number?`,
`float?`, `boolean?` (boxed and reference-counted like strings) alongside
`string?`. The payload type is inferred from the `Some(...)` values the
function returns, so every `return Some(x)` in one function must wrap the
same scalar type. `Some`/`None`, `is_some`/`is_none`, `unwrap_or`,
`if let Some(v)` and the `?` operator all work, interpreted and natively.
`result` with `Ok`/`Err`/`is_ok`/`is_err`/`unwrap_or`/`if let Ok`/`if let Err`
and `?` propagation works the same way. Err payloads can be strings,
scalars, lists, maps or options in native builds: the payload type is
inferred from each function's `Err(...)` sites, `?` propagations and how the
`if let Err(e)` binding is used, and mixed payload types in one function keep
it in the interpreter. `Err([1, 2])`, `Err({"code": 7})`, `Err(Some(5))` and
`Err(None)` all compile natively and print exactly as the interpreter does. Result-typed function parameters work in native builds too: the Ok
payload type is inferred from how the parameter is used (`unwrap_or(r, 0)`
pins a number payload, arithmetic or comparisons on a `let v = r?` /
`if let Ok(v)` binding pin it too), and every use must agree. A result
parameter whose payload cannot be inferred keeps the function in the
interpreter. Option-typed parameters work the same way (`o: option`, same
use-site inference, `if let Some(v)` and `let v = o?` bindings pin the
payload). String-payload option/result parameters also cross the JIT call boundary
(via `Ret::OptStr` / `Ret::ResStr`), and `return f(x)` pass-through of an
option or result infers through, payload types included.

### No null in JSON

`json.parse` never produces `null`: JSON `null` becomes `None`, and invalid
JSON also returns `None` instead of `null`. `json.stringify` writes `None`
back out as `null`, so round-trips keep working.

The `null` literal itself is gone from the language: it remains accepted as
a deprecated alias for `None` so older programs keep running, but new code
should write `None`. (`is_null` still exists for the runtime's internal
"missing value" cases, like reading an absent map key.)

### Lists in native builds

Native-compiled functions can build and use local lists of numbers, floats or
strings: `[1, 2, 3]`, `[12.5, 3.25]` and `["a", "b"]` literals, plus `push`,
`set_at`, `at` and `len`. The first element decides the element kind, and a
literal that mixes kinds is refused rather than coerced. A list of floats keeps
each value's bit pattern in its slot, so `at` on it returns a float. Lists are
reference-counted with copy-on-write, so `let b = push(a, x)` keeps `a`
unchanged, exactly like the interpreter. Lists cannot be function parameters or
return types in native builds yet.
