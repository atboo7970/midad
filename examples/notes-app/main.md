---
midad: "0.1"
module: notes_app
imports:
  - ./lib/store.md
  - ./lib/web/responses.md
  - ./lib/web/request.md
  - ./lib/web/validate.md
  - ./lib/web/view.md
permissions:
  listen: ["127.0.0.1:8795"]
---

# Notes

A small web application, split the way an application should be: the routes are
here and nowhere else, the data lives in `lib/store.md`, and the rest is
[midad-web](../../lib/midad-web): responses, request reading, validation and the
HTML page all come from the framework, vendored under `lib/web/`.

`main.md` is the only file with routes, so it is the only file that decides what
the program serves. Its frontmatter is also the only permission grant: the
libraries can read and write nothing, whatever they might want to.

Start it with `midad run .` from this directory, then:

    curl -s 127.0.0.1:8795/
    curl -s -X POST 127.0.0.1:8795/notes -d '{"title":"buy ink"}'
    curl -s 127.0.0.1:8795/notes

## Routes

```route:GET /
return view.fragment(200, view.page("Notes", "<h1>Notes (" + str(len(store.all_notes())) + ")</h1>" + view.items(store.all_notes(), "title")));
```

```route:GET /notes
return responses.ok(store.all_notes());
```

```route:POST /notes
let problem = validate.check_text(req, "title", 200);
if (problem != "") {
  return responses.bad_request(problem);
}
return responses.created(store.add_note(request.text(req, "title")));
```

```route:GET /notes/:id
let found = store.find_note(request.id(req, "id"));
if (is_none(found)) {
  return responses.not_found("note");
}
return responses.ok(unwrap_or(found, {}));
```

```route:DELETE /notes/:id
if (not store.remove_note(request.id(req, "id"))) {
  return responses.not_found("note");
}
return responses.no_content();
```
