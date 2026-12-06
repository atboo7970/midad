# midad: language brief for writing programs

This is everything you need to write a correct midad program. It is a language
brief only: no build tooling, no repository layout, no discussion of the
implementation.

## What a program is

An midad program is a Markdown file. It must start with YAML frontmatter that
declares the format version; a plain Markdown file without it is never executed.

These are the exact first bytes of the file. `midad` is the format version and
`module` is this file's own name; both are required. Pick any name for the
module.

```
---
midad: "0.1"
module: evens
```

A complete, runnable program is [brief/evens.md](brief/evens.md); read it
first. It has the frontmatter, a `fn` block and an `exec` block.

Two block tags matter:

- ` ```fn ` holds function definitions.
- ` ```exec ` is the entry point: its statements run in order, top to bottom.

Other fenced blocks (```rust, ```text, ...) are ignored. A file may have several
`fn` blocks and exactly one `exec` block.

## Values and types

| type | written as | example |
| --- | --- | --- |
| `number` | whole numbers | `42`, `-7` |
| `float` | decimals | `3.5`, `2.0` |
| `string` | double quotes | `"hello"` |
| `boolean` | keywords | `true`, `false` |
| `list` | square brackets | `[1, 2, 3]`, `[]` |
| `map` | braces, string keys | `{"a": 1}`, `{}` |
| `option` | `Some(x)` or `None` | `Some(3)` |
| `result` | `Ok(x)` or `Err(e)` | `Ok(1)` |

A variable's type is fixed when it is declared. `let` declares a mutable
variable, `const` declares one that cannot be reassigned.

```
let count = 0;          // mutable
const limit = 10;       // fixed
count = count + 1;      // fine
```

### Type names in signatures

These are the exact words to use for a parameter or return type: `number`,
`float`, `string`, `boolean`, `list`, `map`, `option`, `result`, `any`, `void`.

A function that returns nothing is `void`. A function that may return `None` is
`option`. A function that returns `Ok` or `Err` is `result`. There is no
`Result<T, E>` and no `Option<T>`: the payload is not part of the type, it is
checked when the value is used. `number?` and `string?` also parse, as sugar for
`option`.

### String escapes

Inside a double-quoted string these are the only escapes: `\"` for a quote,
`\\` for a backslash, `\n` for a newline, `\t` for a tab. Any other backslash
sequence is a parse error. There is no `\r` and no `\u`.

## Statements

```
if (x > 0) {
  print("positive");
} else {
  print("not positive");
}

let i = 0;
while (i < 5) {
  print(str(i));
  i = i + 1;
}
```

Every statement ends with `;`. Braces are required. Blocks nest.

A block opens on the line that ends with `{` and closes on a line of its own
that starts with `}`. A whole `if` also fits on one line, with or without an
`else`: `if (x > 0) { print("a"); } else { print("b"); }`.

A statement ends with `;`, not with the end of its line: while a `(`, `[` or `{`
is still open, the next line continues the same statement, so a list, a map or an
argument list can be written one item per line with a comma after each. A line
that opens a block (`if (…) {`, `else {`, `par … {`) is not a continuation.

`if let` unwraps an option or result and runs the block only when it matches:

```
if let Some(v) = maybe(3) {
  print(str(v));
} else {
  print("nothing");
}
```

`if let Ok(...)` and `if let Err(...)` work the same way on a `result`. Both need
a function that returns one; here is the whole thing, since `result` payloads
are not in the type:

```
function half(n: number): result {
  if (n % 2 == 0) {
    return Ok(n / 2);
  }
  return Err("odd");
}
```

```
if let Ok(v) = half(8) {
  print(str(v));
}
if let Err(e) = half(3) {
  print(str(e));
}
```

## Functions

Functions are declared in `fn` blocks with typed parameters and a typed return
value. Inside the block the syntax is `function name(a: number, b: string):
number { ... }`; a function that returns nothing is declared `void` and its body
may end without a `return`. See [brief/evens.md](brief/evens.md) for one that
returns a boolean.

Recursion is allowed. Every path through the body must end in a `return`, or
the function must be declared `void`; otherwise the type checker rejects the
program. A `return` inside an `if`, `while` or `if let` block counts for that
path, and it ends the function there, so a body may return from inside an `if`
and again from its last line. A path that can reach the closing `}` without
returning is the error, and the usual fix is one more `return` after the block.

A parameter typed `fn` takes the name of a function: `function twice(f: fn,
x: number): number { return f(f(x)); }` is called as `twice(double, 3)`. The
name has no parentheses and must be written out; it cannot be stored in a list,
returned, assigned with `let` or computed. There are no closures. Each distinct
function you pass gets its own checked copy, so the types come from the call:
`twice(shout, 3)` with a string function is a type error. See
[../examples/function_refs.md](../examples/function_refs.md).

## A parallel loop

`par` runs independent iterations on worker threads and adds up one accumulator:

```
let total = 0;
par i in 0..n with total {
  total = total + i;
}
```

The body may use `i`, the accumulator and its own locals, and nothing else from
outside: the iterations must not share state. The accumulator must be a number
and may only be updated as `total = total + something`. `return` and another
`par` are not allowed inside the body. The interpreter runs the same loop
serially and prints the same number.

## Operators

`+ - * / %` for arithmetic, `+` also concatenates strings, `== != < <= > >=` for
comparison, `&& || !` for booleans. `/` always yields a float, so `7 / 2` is 3.5;
integer division is `idiv(a, b)`, which floors, so `idiv(-7, 2)` is -4.
Parentheses group as usual.

## Builtins

| builtin | does |
| --- | --- |
| `print(x)` | prints one line |
| `len(x)` | length of a string, list or map |
| `str(x)`, `int(x)`, `float(x)` | convert between scalar types |
| `split(s, sep)` | list of pieces of `s` |
| `join(list, sep)` | string from a list |
| `push(list, v)` | list with `v` appended |
| `at(list, i)` | element `i`, typed `any` |
| `get(map, k)` | option: the value at key `k`, `None` if absent |
| `put(map, k, v)` | map with `k` set to `v` |
| `has(map, k)` | whether the key exists |
| `keys(map)` | list of keys |
| `chars(s)` | list of one-character strings |
| `trim(s)`, `upper(s)`, `lower(s)` | string transforms |
| `replace(s, from, to)` | string replace |
| `contains(s, x)` | substring or membership test |
| `Some(x)`, `Ok(x)`, `Err(e)`, `None` | build options and results |
| `is_some(x)`, `is_none(x)`, `is_ok(x)`, `is_err(x)` | test them |
| `unwrap_or(opt, default)` | the value inside, or `default` |
| `json_get(doc, key)` | option: a top-level JSON key's value, `None` if absent or unparsable |
| `type_of(x)` | the value's type as a string |

`get` and `json_get` return an option, so they combine with `if let Some(v) =`
and with `unwrap_or(get(m, "k"), default)`. `at`, the payload of an option, and
the value bound by `if let` are `any`: wrap them in `int()`, `str()`, `float()`
or `len()` before using them as a number or a string. `is_some`, `is_none`,
`is_ok` and `is_err` take an option or a result.

## Two complete examples

Read these as files rather than as quoted blocks, so nothing is lost in
nesting:

- [brief/evens.md](brief/evens.md) prints `30`: a function, a `while` loop, an
  `if`, and integer arithmetic.
- [brief/names.md](brief/names.md) prints `ADA`, `GRACE`, `ALAN` and then
  `ada | grace | alan`: `split`, `at`, `len`, `trim`, `upper` and `join`.

## Things that trip people up

- Every statement needs its `;`. Missing one is a parse error.
- A variable must be declared with `let` or `const` before it is used.
- Types are fixed: do not assign a string to a variable declared as a number.
- `print` takes one argument and adds the newline itself.
- `len` works on strings, lists and maps; there is no `.length` property.
- A list holds `any`, so every read needs a cast before it is arithmetic or a
  string: `total = total + int(at(nums, j));`, `if (str(at(words, i)) == "cat")`.
  `at` alone gives you a value the checker will not let you add or compare.
- `for x in xs {` loops over a list; `x` is a list element, so it needs the same cast as `at`:
  `for n in nums { total = total + int(n); }`. Over a range, use `par i in A..B with total {`.
- A `fn` block defines functions; code that should run goes in `exec`.
- One statement per line, except a whole block on one line: `if (x > 0) { print("a"); }`
  parses, and so does `while (i < n) { i++; }` and `if (c) { a(); } else { b(); }`.
  Multi-line blocks keep `{` last on its line.
- A statement can span lines while a bracket is open, which is how a list, a map
  or a call is written one item per line:
  `let xs = [` then `  1,` per line, then `];`. A trailing comma before the
  closing bracket is allowed.
- The `?` operator is only valid inside a function that returns `option` or
  `result`; it unwraps or returns the `None`/`Err` early.
