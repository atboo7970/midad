# Friction log

What actually got in the way while writing real midad programs. Everything here
was hit while building `examples/job-tracker/` and `site/`; nothing is
speculative. Each entry says what was missing, how it was worked around, and
what it would cost to fix.

## 1. No date or time functions

There is no `now()`, no parse and no format. The job tracker stores dates as
`"2026-12-03"` strings and compares them with string ordering, which works only
because ISO dates sort lexicographically and because string comparison landed
recently. Anything needing "30 days from today" has no expression in the
language.

Workaround: keep dates as strings, compute nothing.
Fix: `now(): number`, `date_format(number, string): string`, `date_parse(string): option<number>`.

**Fixed (Dec 3):** `time.now()` gives epoch ms, `time.iso(ms)` an ISO-8601 UTC string, `time.date(ms)` the date part, `time.parse(text)` an option of epoch ms (None, never an abort), `time.add_days(ms, n)` shifts by whole days. UTC only; no timezone database is bundled.

## 2. `json_get` re-parses the whole document on every call

Every `json_get(text, key)` runs `serde_json::from_str` on the full string. A
record with eight fields is eight full parses. The tracker's file is a few KB so
it is invisible, but this is O(fields x size) and would show at a few MB.

Workaround: none; keep files small.
Fix: parse once into a value and index it (`json_parse(text): result<json, string>`
plus `json_at(value, path)`).

**Fixed (Dec 3):** `json.parse(text)` once, then `json.at(value, "a.b.0.c")` walks the parsed value without parsing again.

## 3. `json_get` returns strings for everything

A JSON number comes back as a string, so `int(json_get(j, "count"))` is needed,
and `int()` aborts the program on a bad value. A missing key and a JSON `null`
both come back as `none`, so the two cannot be told apart.

Workaround: `unwrap_or` plus `int()` on every numeric field.
Fix: typed accessors, or a parsed JSON value type with `as_number`.

## 4. Routes see no request headers and set no response headers

The route body gets `method`, `path`, `params`, `query` and `body`. There is no
`User-Agent`, `Accept`, `Cookie` or `If-None-Match`, and `respond_html` sets only
the content type. The landing page inlines its CSS in the HTML string because
there is no way to serve a second response with a different content type from
the same site without another route.

Workaround: one HTML route, CSS inline.
Fix: `req.headers` map, and a `respond(status, body, headers)` shape.

**Fixed (Dec 3):** `get(get(req, "headers"), "user-agent")` reads request headers (lowercase names), and `respond(200, body, {"cache-control": "no-store"})` sets response headers. `content-type` in that map replaces the JSON default.

## 5. A site cannot render its own 404

An unmatched path returns the server's JSON `404` before any route runs, and
there is no catch-all route (`GET /*`), so a single-page site cannot answer with
its own page.

Workaround: link only to paths that exist.
Fix: allow a `*` path segment that matches the rest of the path.

**Fixed (Dec 3):** a trailing `*` in a route path matches the rest of the path, so `route:GET /*` is a catch-all and `route:GET /files/*` is a prefix route (the rest arrives as `get(get(req, "params"), "*")`). Unmatched paths still answer 404 JSON when no catch-all exists.

## 6. Only JSON request bodies are accepted

A form post (`application/x-www-form-urlencoded`) is rejected with
`invalid JSON body` before the route body runs, so an HTML form cannot post to
an midad route today.

Workaround: none; the site has no form.
Fix: pass the raw body and let the route parse it.

## 7. ~~`print` does not exist in the native path~~ **Fixed (Dec 3)**

`print` is interpreter-only. A program that logs cannot be built with
`midad build --native`. It now lowers to a runtime helper in both native
backends.

Workaround: return values instead of printing.
Fix: lower `print` to the runtime shim.

## 8. No string interpolation

Concatenation plus `str()` on every number: `"served: " + str(served)`. Long
HTML assembly becomes a chain of `+`.

Workaround: build with `+`, or read a template file and `replace()`.
Fix: template literals, or `format("...{}", args)`.

## 9. Errors abort the whole request

A failed `read_file` or `int()` returns a 500 with the message as JSON, and
there is no `try`/`catch` to handle it per request.

Workaround: `unwrap_or` with a fallback everywhere.
Fix: `try`/`catch`, or make the fallible builtins return `result`.

## 10. `int()` / `float()` abort on bad input

They parse strings, but a non-numeric string is a hard error rather than a
`none`/`Err`, so user-supplied input cannot be validated.

Workaround: none, or validate with `contains`/`chars` first.
Fix: `int_or(string, number): number` or a `result`-returning parse.

**Fixed (Dec 3):** `int.parse(s)` and `float.parse(s)` return an option (None when the text is not a number), and `int_or(s, n)` / `float_or(s, n)` return a fallback. `int()` itself still aborts on a bad string, because changing its return type would break every existing program; use the parse form for user input.

**Also fixed (Dec 3, later):** the parse forms now exist in the C and Cranelift backends as well, not only in the interpreter. Before this, `int("abc")` in a compiled program returned `0` and `int.parse("abc")` returned `Some(0)`; both now refuse. `int()` of a float outside the i64 range is an error instead of saturating to the maximum.

## Smaller things

- `number` is `i64` and `float` is separate with no implicit conversion, so
  mixing them is a type error at every site.
- State resets on restart unless the frontmatter sets `persist: <file>`. This
  is documented now (docs/vps-deploy.md) but was not before.
- ~~No static file serving~~ **Fixed (Dec 3):** `static: "./public"` in the frontmatter serves files for any path no route matched, with content types by extension, `index.html` for `/`, and `..`/symlink escapes refused. Blocking file reads happen inside the request handler, which is fine for small assets and is not yet offloaded to a blocking pool.
