---
midad: "0.1"
module: demo
imports:
  - ./responses.md
  - ./request.md
  - ./validate.md
  - ./view.md
permissions:
  listen: ["127.0.0.1:8796"]
---

# A demo app on midad-web

Five routes and one piece of state, written the way an app on this framework is
written: the route bodies are short because the shape of a response, the reading
of a request and the checking of a field all live in the framework.

Start it with `midad run .` from this directory, then:

    curl -s 127.0.0.1:8796/
    curl -s -X POST 127.0.0.1:8796/notes -d '{"title":"buy ink"}'
    curl -s -X POST 127.0.0.1:8796/notes -d '{"title":""}'
    curl -s 127.0.0.1:8796/notes
    curl -s 127.0.0.1:8796/whoami
    curl -s -o /dev/null -w '%{http_code}\n' -X DELETE 127.0.0.1:8796/notes/1

## State

```state
notes: list = [];
next_id: number = 1;
```

## Model

```fn
function add_note(title: string): map {
  let note = {"id": next_id, "title": title, "done": false};
  notes = push(notes, note);
  next_id = next_id + 1;
  return note;
}

function find_note(id: number): option {
  let i = 0;
  while (i < len(notes)) {
    if (get(at(notes, i), "id") == id) {
      return Some(at(notes, i));
    }
    i = i + 1;
  }
  return None;
}

function remove_note(id: number): boolean {
  let kept = [];
  let found = false;
  let i = 0;
  while (i < len(notes)) {
    if (get(at(notes, i), "id") == id) {
      found = true;
    } else {
      kept = push(kept, at(notes, i));
    }
    i = i + 1;
  }
  notes = kept;
  return found;
}
```

## Before every request

A `before` block runs on every matched request, in the same scope the route body
then runs in. That is the language's middleware, and what it declares is the
request's state: `/whoami` below reads `request_line` without being handed it.

```before
let request_line = str(get(req, "method")) + " " + str(get(req, "path"));
print(request_line);
```

## Routes

```route:GET /
return view.fragment(200, view.page("Notes", "<h1>Notes (" + str(len(notes)) + ")</h1>" + view.items(notes, "title")));
```

```route:GET /whoami
return responses.ok({"request": request_line});
```

```route:GET /notes
return responses.ok(notes);
```

```route:POST /notes
let problem = validate.check_text(req, "title", 200);
if (problem != "") {
  return responses.bad_request(problem);
}
return responses.created(add_note(request.text(req, "title")));
```

```route:GET /notes/:id
let found = find_note(request.id(req, "id"));
if (is_none(found)) {
  return responses.not_found("note");
}
return responses.ok(unwrap_or(found, {}));
```

```route:DELETE /notes/:id
if (not remove_note(request.id(req, "id"))) {
  return responses.not_found("note");
}
return responses.no_content();
```
