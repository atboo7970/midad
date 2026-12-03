---
midad: "0.1"
module: notes_app
imports:
  - ./lib/store.md
  - ./lib/validate.md
  - ./lib/view.md
permissions:
  listen: ["127.0.0.1:8795"]
---

# Notes

A small web application, split the way an application should be: the routes are
here and nowhere else, the data lives in `lib/store.md`, the checks in
`lib/validate.md`, and the HTML in `lib/view.md`.

`main.md` is the only file with routes, so it is the only file that decides what
the program serves. Its frontmatter is also the only permission grant: the
libraries can read and write nothing, whatever they might want to.

Start it with `midad run .` from this directory, then:

    curl -s 127.0.0.1:8795/
    curl -s -X POST 127.0.0.1:8795/notes -d '{"title":"buy ink"}'
    curl -s 127.0.0.1:8795/notes

## Routes

```route:GET /
return respond_html(200, view.page(store.all_notes()));
```

```route:GET /notes
return respond(200, store.all_notes());
```

```route:POST /notes
let problem = validate.check_note(req);
if (problem != "") {
  return respond(400, {"error": problem});
}
let created = store.add_note(get(get(req, "body"), "title"));
return respond(201, created);
```

```route:GET /notes/:id
let id = int_or(get(get(req, "params"), "id"), -1);
let found = store.find_note(id);
if (is_none(found)) {
  return respond(404, {"error": "no note with that id"});
}
return respond(200, unwrap_or(found, {}));
```

```route:DELETE /notes/:id
let id = int_or(get(get(req, "params"), "id"), -1);
if (not store.remove_note(id)) {
  return respond(404, {"error": "no note with that id"});
}
return respond(204, {});
```
