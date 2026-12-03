# notes-app

A framework-sized midad project: four files, one program.

```
notes-app/
  midad.toml        the project: name and entry
  main.md           the routes, and the only permission grant
  lib/store.md      the data: state and every function that changes it
  lib/validate.md   the checks: request in, sentence out
  lib/view.md       the HTML
```

`midad run .` from this directory, then:

```console
$ curl -s 127.0.0.1:8795/
<!doctype html><html><head><title>Notes</title></head><body><h1>Notes (0)</h1><ul></ul></body></html>
$ curl -s -X POST 127.0.0.1:8795/notes -d '{"title":"buy ink"}'
{"done":false,"id":1,"title":"buy ink"}
$ curl -s -X POST 127.0.0.1:8795/notes -d '{"title":""}'
{"error":"title must not be empty"}
$ curl -s 127.0.0.1:8795/notes
[{"done":false,"id":1,"title":"buy ink"}]
$ curl -s -o /dev/null -w '%{http_code}\n' -X DELETE 127.0.0.1:8795/notes/1
204
```

The split is the point, and it is enforced rather than suggested:

- Only `main.md` has routes. A route in an imported file is refused with
  `E0316`, so the file that decides what the program serves is the file you
  would open to find out.
- Only `main.md` grants permissions. `lib/store.md` could not read a file even
  if it wanted to, because an import cannot widen the program that imports it.
- `lib/store.md` owns the state. Nothing else touches `notes`, so a wrong note
  has one place to look.
- `lib/web/` is [midad-web](../../lib/midad-web) vendored in: responses, request
  reading, validation and the page layout. A route body is now four lines,
  because the shape of an answer is not decided per route.
- The module name of every imported file matches its file name, which
  `midad check .` verifies with `W004`.
- Each file is a module, so the route that renders the page says
  `view.page(store.all_notes())` and nothing has to be guessed from context.
  Inside `lib/store.md`, its own functions call each other unqualified.

`midad check .` on this directory reports `ok (4 files)`.
