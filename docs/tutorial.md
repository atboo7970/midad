# Tutorial: a reading list, from a first line to a running server

This is one program, built in eleven steps. Every output below is copied from a
real run on this machine, and every file is complete enough to save and run. By
the end you have a Markdown file that the checker accepts, the interpreter runs,
both native backends compile, and a browser can talk to.

If you have not installed midad yet, [getting-started.md](getting-started.md)
covers that in a page. This document is about writing a program.

## What you are building

A tool over a small JSON file of books. It starts as one function, grows lists
and maps, reads and writes a file under a permission you grant in the file
itself, answers a CLI command, keeps a counter in `state`, renders an HTML page,
and serves two routes.

## Step 1: the smallest program that runs

Create `reading_list.md`:

    ---
    midad: "0.1"
    module: reading_list
    ---

    # Reading list

    ```fn
    function describe(title: string, pages: number): string {
      return title + " (" + str(pages) + " pages)";
    }
    ```

    ```exec
    print(describe("The C Programming Language", 272));
    ```

    midad run reading_list.md

    The C Programming Language (272 pages)

Three things to notice.

The frontmatter is what makes the file executable. Without a `midad:` version
key the file is prose and midad refuses it:

    $ midad run plain.md
    plain.md:1:1
      × E0001: not an executable midad file: missing YAML frontmatter with a
      │ `midad:` version key

A `fn` block holds function declarations. An `exec` block holds the statements
that run, in order. Both live inside a Markdown file, so the explanation and the
code stay in one place instead of drifting apart.

`str(pages)` is not optional. There is no implicit conversion between `number`
and `string`, and the checker says so before the program runs.

## Step 2: the checker catches the mistake before you run it

This is the same program with the `str()` removed:

```exec
let pages = 412;
let title = "Dune";
let line = title + pages;
print(line);
```

    $ midad check reading_list.md
    reading_list.md:9:12
      × E0230: operator cannot combine string and number
        ╭─[reading_list.md:9:12]
      8 │ let title = "Dune";
      9 │ let line = title + pages;
        ·            ──────┬──────
        ·                  ╰── operator cannot combine string and number
     10 │ print(line);
        ╰────

    reading_list.md:10:7
      × E0241: unknown variable `line`

The first error is the real one; the second follows from it, because `line` was
never bound. Both carry a file, a line, a column and a span. Nothing ran: the
checker stopped the program before the interpreter saw it.

`midad check` is the loop to work in. It is fast enough to run on every save and
it never has side effects.

## Step 3: lists and loops

```exec
let books = ["Dune", "Solaris", "Roadside Picnic"];
let i = 0;
while (i < len(books)) {
  print(str(i + 1) + ". " + at(books, i));
  i = i + 1;
}
```

    1. Dune
    2. Solaris
    3. Roadside Picnic

`len` and `at` are builtins, and `at(list, i)` is how you read a position: there
is no `books[i]` syntax. The loop is a `while` with an explicit counter, which is
the only loop form in the language today.

One limit worth knowing now: the checker does not reject a mixed list. This
compiles and runs, and prints `2`:

```exec
let xs = ["a"];
push(xs, 3);
print(str(len(xs)));
```

So a list is a container the checker tracks loosely rather than a typed array.
`docs/LIMITS.md` records what is and is not checked; treat a list that holds one
kind of value as a rule you keep, not one the checker enforces.

## Step 4: maps and json

```exec
let book = {"title": "Dune", "pages": 412, "read": false};
print(get(book, "title"));
let doc = json.stringify(book);
print(doc);
let back = json.parse(doc);
print(get(back, "title"));
```

    Dune
    {"pages":412,"read":false,"title":"Dune"}
    Dune

Map keys are sorted on output, so `json.stringify` is deterministic and a test
that compares two strings works. `get` returns `option`, which is why the next
step matters.

## Step 5: options, and the type error that teaches you the shape

`json_get` reads a key out of json text and returns `option`, because the key may
not be there. Using the result as if it were a list is an error:

```exec
let books = json_get(text, "books");
print(str(len(books)) + " books");
```

    × E0230: type mismatch: expected list, found option

That message is the language being honest about a real case: the key might be
missing. There are two ways to handle it, and you will use both.

    if let Some(books) = json_get(text, "books") {
      print(str(len(books)) + " books");
    }

    let books = unwrap_or(json_get(text, "books"), []);

`if let Some(x)` runs the body only when the value is there. `unwrap_or` supplies
a default. Neither one hides the missing case, which is the point.

## Step 6: files, and why the permission lives in the file

Add a `permissions` block to the frontmatter. This is the whole security model:
a program declares what it may touch, and the checker refuses anything that is
not declared.

    ---
    midad: "0.1"
    module: reading_list
    permissions:
      fs_read: ["books.json"]
      fs_write: ["books.json"]
    ---

```exec
let doc = "{\"books\": [{\"title\": \"Dune\", \"pages\": 412}]}";
let ok = is_ok(write_file("books.json", doc));
print(str(ok));
if let Some(text) = read_file("books.json") {
  print(text);
}
```

    true
    {"books": [{"title": "Dune", "pages": 412}]}

Remove the `permissions` block and the same call is refused before it runs:

    × E0300: `read_file` on "books.json" is not permitted: missing `fs_read`
    │ permission

A grant names an exact path. A path the program computes at runtime needs `"*"`
granted explicitly, and the runtime checks the target again on every call.

## Step 7: a CLI command in the same file

A `command:NAME` block runs when you pass the name after the file. This is how
one Markdown file becomes a small tool with subcommands.

    ```command:count
    if let Some(text) = read_file("books.json") {
      let books = unwrap_or(json_get(text, "books"), []);
      print(str(len(books)) + " books");
    }
    ```

    $ midad run reading_list.md count
    30 books

The body runs with the same permissions as the rest of the file, and with no
arguments in scope unless the block declares them.

## Step 8: state that survives between statements

```state
visits: number = 0
```

```exec
visits = visits + 1;
print("visit " + str(visits));
visits = visits + 1;
print("visit " + str(visits));
```

    visit 1
    visit 2

A `state` block declares a value once and every block in the file sees it. In the
interpreter it lives for the run. In a server it lives for the process, which is
what makes it useful for counters and caches, and what makes it wrong for
anything per-request.

## Step 9: an HTML page from a template

```html:page
doctype html
html
  head
    title {{ title }}
  body
    h1 {{ title }}
    ul
      | {{! items }}
```

```exec
let title = "Reading list";
let books = ["Dune", "Solaris"];
let items = "";
let i = 0;
while (i < len(books)) {
  let book = at(books, i);
  items = items + "<li>" + book + "</li>";
  i = i + 1;
}
print(html("page"));
```

    <!doctype html><html><head><title>Reading list</title></head><body><h1>Reading list</h1><ul><li>Dune</li><li>Solaris</li></ul></body></html>

Indentation is the nesting, in the style of Pug. `{{ expr }}` inserts a value and
escapes it; `{{! expr }}` inserts it raw, which is how the `items` string above
becomes markup instead of text. The escaping default is deliberate: a title
containing `<b>` stays text unless you say otherwise.

A template can also take its data as a map, which is how one page gets rendered
from more than one place:

```exec
let title = "Solaris";
print(html("page", {"title": title, "items": "<li>Lem</li>"}));
```

A hole the map does not bind is caught by `midad check` (`E0241`), so a template
called with the wrong names fails before the server starts rather than at the
request that renders it.

## Step 10: two routes, and a real HTTP response

    ---
    midad: "0.1"
    module: reading_list
    permissions:
      fs_read: ["books.json"]
      listen: ["127.0.0.1:8099"]
    ---

    ```route:GET /books
    if let Some(text) = read_file("books.json") {
      return respond(200, json.parse(text));
    }
    return respond(404, "no books.json");
    ```

    ```route:GET /health
    return respond_html(200, "<h1>ok</h1>");
    ```

    $ midad run reading_list.md

    $ curl -i http://127.0.0.1:8099/books
    HTTP/1.1 200 OK
    content-type: application/json
    content-length: 40

    {"books":[{"pages":412,"title":"Dune"}]}

    $ curl http://127.0.0.1:8099/health
    <h1>ok</h1>

Two things that surprise people here. A route body must return a response; a
route that falls off the end is `E0210`, not an empty 200. And `respond` sends
json: a string body arrives JSON-encoded, with quotes, which is why `/books`
passes `json.parse(text)` rather than `text`. `respond_html` sends the string as
it is.

Code that every route needs goes in a `before` block. It runs on each matched
request before the route body, in the same scope the body then runs in, so what
it declares is the request's state and the route reads it without being handed
it. A `return` there answers the request and the route never runs:

    ```before
    let who = unwrap_or(get(get(req, "headers"), "x-user"), "anonymous");
    ```

A path no route matches never runs it, so a guard here costs nothing on a stray
request.

## Step 11: compile it

The same file becomes a native executable. Two backends, same source:

    $ midad build --native-all reading_list.md -o reading_list
    built reading_list (native executable via C, whole program)

    $ midad build --native-all --backend cranelift reading_list.md -o reading_list-cl
    built reading_list-cl (native executable, whole program)

    $ ./reading_list
    The C Programming Language (272 pages)

`--native-all` compiles the whole program, including the `exec` block, so the
binary is the program. Without it you name the function you want exported and get
a library-style entry point instead.

A native binary keeps the permission checks: the grants are baked in at build
time, and a program whose path is computed at runtime is refused rather than
given a wildcard it did not ask for. `docs/LIMITS.md` lists what each backend
does not cover yet.

## Step 12: split it into files

Everything so far lived in one file. A real program does not have to. Name the
files you want in the frontmatter, relative to the file that imports them:

```yaml
imports:
  - ./lib/format.md
```

`lib/format.md` is an ordinary midad file, frontmatter and all:

```fn
function pad(s: string, width: number): string {
  let out = s;
  while (len(out) < width) {
    out = out + " ";
  }
  return out;
}
```

Whatever it declares (functions, state, types, `html:` templates) joins this
program, under the file's module name. `lib/format.md` declares `module: format`,
so its function is called `format.pad(...)` from here. Inside `format.md` itself
it is still just `pad`, because that is the file's own code.

What it does **not** do is run: its `exec`, its routes and its commands are
dropped, so importing a library can never start something.

Its `permissions:` are dropped too. Only the importing file's frontmatter grants
anything, which is what stops a library from widening the program that uses it.

Check it with the file that imports it and the whole project is checked,
including the imported files, with errors reported against the file they came
from:

```console
$ midad check report.md
report.md: ok (2 files)
```

To run a whole directory, give it a `midad.toml`:

```toml
[project]
name = "report"
entry = "main.md"
```

and then `midad run .` from that directory. `midad build` bundles every file, so
a bundled project keeps its file boundaries.

A working example with a diamond in its import graph:
[examples/ledger](../examples/ledger). It runs on the interpreter and prints the
same output through both native backends.

## What this tutorial did not cover

Concurrency (`par`), `result` and `?`, native library calls through `native:`
blocks, `ai:intent` fallbacks, and `type`/`interface` declarations are all in the
language. [SPEC.md](../SPEC.md) is the reference for those, and
[LIMITS.md](LIMITS.md) is the honest list of what does not work.

Two habits worth keeping from this tutorial: run `midad check` before `midad
run`, and keep the permissions block as small as the program allows. Both are
cheap, and both catch a class of mistake before it becomes a mystery at runtime.

## Step 13: use a framework, or write one

`lib/midad-web` is a small web framework written in midad, for midad. Four
modules, each owning one decision:

    responses.md   the shape of every answer, errors always {"error": "..."}
    request.md     reading a param or a body field without nested get()
    validate.md    one sentence per bad field, in the framework's words
    view.md        escaping, a page layout, a list

An app vendors those four files into its own `lib/web/` and imports them. This
is a whole route from `examples/notes-app/main.md`:

```route:POST /notes
let problem = validate.check_text(req, "title", 200);
if (problem != "") {
  return responses.bad_request(problem);
}
return responses.created(store.add_note(request.text(req, "title")));
```

Three lines of work and one of guard. The error wording, the response shape and
the reading of the body are not decided here, which is the point: a second route
cannot invent a different answer.

Two apps on the framework ship with the repo, and they are different shapes on
purpose. `examples/notes-app` is JSON and HTML over a list.
`examples/links-app` answers with a `302` and a `location` header, generates a
short code, and counts visits. If the framework only fit the app it was written
for, the second one would show it.

Why vendor rather than import from `../../lib/midad-web`? Because a project that
imports from outside its own directory does not travel, and `midad check` says so
with `W002`. There is no package manager yet; copying four files is the honest
answer until there is one.
