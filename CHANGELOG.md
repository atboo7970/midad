# Changes

midad is pre-0.1 and breaking changes are cheapest now, so they are made
deliberately and written down here rather than smoothed over. Each entry says
what changed and what to do about it.

## Unreleased

### `get(map, key)` on a missing key returns `None`

`get` returned a null value for a key that was not there. It now returns an
empty option, which is what `docs/LLM-BRIEF.md` documented and what the C
backend already did, so the interpreter was the odd one out.

Why it matters: the obvious way to read an optional field failed.

    unwrap_or(get(get(req, "headers"), "x-user"), "anonymous")

gave null instead of `"anonymous"`, and the next `+` on it failed with
`operator cannot combine string and null`.

What to do:

- Reading a key you know is there needs no change: `get` still returns the value
  itself, not `Some(value)`.
- Reading a key that may be absent: `unwrap_or(get(m, "k"), default)`,
  `is_none(get(m, "k"))`, or `if let Some(v) = ...`.
- `is_null(get(m, "k"))` no longer holds; `is_null` still exists for the
  runtime's internal missing-value cases.

`unwrap_or`'s own semantics are unchanged: it replaces an empty option, not a
null.

### `html("NAME", {"k": v})` binds a template's holes

A template used to render in the caller's scope, so it could only be used where
its data happened to be named the same. The second argument binds names for the
holes, and the checker binds the map's literal keys so a misspelled hole is
`E0241` at check time. Old calls without a map still work.

### `before` blocks: middleware and per-request state

A `before` block runs on every matched request, in the same scope its route then
runs in, so what it declares is the request's state and a `return respond(...)`
in it answers the request. A `before` block in an imported file is refused
(`E0319`); a `before` block with no routes is `E0255`.

### A route can mount a handler: `route:GET /items api.list`

A library could not offer a route, because routes belong to the file that serves
them. It still does not decide what is served, but it can supply the code: the
fence names a function, the body is empty, and the function takes one `map` and
returns a `map`. `E0257` if the signature is wrong, `E0256` if there is no such
function, `E0173` if a route has both a handler and a body. A `before` block
still runs first.

### Imports carry namespaces

An imported file's declarations are reached through its `module:` name
(`money.total(...)`, `store.count`, `html("view.page")`), or an `as` alias. A
bare name that two files declare is an error, not a silent choice.

## 0.1

First version with a name. Before this the language was called `mdx`; the
frontmatter key `mdx: "0.1"` is still accepted.
