# mdx: language brief for writing programs

This is everything you need to write a correct mdx program. It is a language
brief only: no build tooling, no repository layout, no discussion of the
implementation.

## What a program is

An mdx program is a Markdown file. It must start with YAML frontmatter that
declares the format version; a plain Markdown file without it is never executed.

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

`if let` unwraps an option or result and runs the block only when it matches:

```
if let Some(v) = maybe(3) {
  print(str(v));
} else {
  print("nothing");
}

if let Ok(v) = parse("12") { print(str(v)); }
if let Err(e) = parse("x") { print(e); }
```

## Functions

Functions are declared in `fn` blocks with typed parameters and a typed return
value. Inside the block the syntax is `function name(a: number, b: string):
number { ... }`; a function that returns nothing is declared `void` and its body
may end without a `return`. See [brief/evens.md](brief/evens.md) for one that
returns a boolean.

Recursion is allowed. A function must return on every path, or the type checker
rejects the program.

## Operators

`+ - * / %` for arithmetic, `+` also concatenates strings, `== != < <= > >=` for
comparison, `&& || !` for booleans. Integer division truncates toward zero.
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
| `at(list, i)` | element `i` |
| `get(map, k)` | value at key `k`, or `None` |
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
| `json_get(doc, key)` | value of a top-level JSON key, or `None` |
| `type_of(x)` | the value's type as a string |

`at`, `get` and the value bound by `if let` are dynamically typed: use `int()`,
`str()`, `float()` or `len()` to say what you want from them.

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
- There is no `for` loop: use `while` with an index.
- A `fn` block defines functions; code that should run goes in `exec`.
- The `?` operator is only valid inside a function that returns `option` or
  `result`; it unwraps or returns the `None`/`Err` early.
