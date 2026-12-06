---
title: A demo app
description: The demo that ships with the midad web library, and the same routes served by the build with every response asserted.
---

The demo is the whole framework in one file: one piece of state, one `before`
block, and six routes whose bodies are short because the shape of a response,
the reading of a request and the checking of a field all live in the modules.
The file is `lib/midad-web/demo.md`, shown below as it ships: the page renders the
repository file itself, so what you read is the bytes the build serves.

## The app

```lib lib/midad-web/demo.md
```

## The same shape, served

Two of the demo's routes, over the same modules, started by the build and
answered with real requests. The first `POST` is the one the demo's own
`POST /notes` answers; the second is the empty title, which
`validate.check_text` refuses in the framework's words. `GET /whoami` reads the
name a `before` block declared, which the route body was never handed.

````midad serve
---
midad: "0.1"
module: demo_routes
imports:
  - ./request.md
  - ./responses.md
  - ./validate.md
permissions:
  listen: ["127.0.0.1:8797"]
---

```before
let seen = str(get(req, "method")) + " " + str(get(req, "path"));
```

```route:POST /notes
let problem = validate.check_text(req, "title", 200);
if (problem != "") {
  return responses.bad_request(problem);
}
return responses.created({"title": request.text(req, "title")});
```

```route:GET /whoami
return responses.ok({"seen": seen});
```
````

```requests
POST /notes {"title":"buy ink"}
POST /notes {"title":""}
GET /whoami
```

```output
POST /notes -> 201 {"title":"buy ink"}
POST /notes -> 400 {"error":"`title` must not be empty"}
GET /whoami -> 200 {"seen":"GET /whoami"}
```

## What the six routes do

- `GET /` renders the list through `view.page` and `view.items`, so a note title
  is escaped and a note called `<script>` is text.
- `GET /whoami` reads `request_line`, which the demo's `before` block declared.
- `GET /notes` answers the list as JSON. `POST /notes` checks the field through
  `validate.check_text` and answers `201`; an empty title is a `400`.
- `GET /notes/:id` and `DELETE /notes/:id` read the path segment with
  `request.id`, and answer `404` through `responses.not_found` when there is no
  such note.

The demo prints each request line to its own stdout as it serves, because its
`before` block has a `print` in it.
