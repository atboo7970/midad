---
midad: "0.1"
module: todo_api
persist: "todos.json"
permissions:
  fs_read: ["todos.json"]
  fs_write: ["todos.json"]
  listen: ["127.0.0.1:8787"]
---

# Todo API

A complete REST service in one Markdown file. State persists to `todos.json`.

## State

```state
todos: list = [];
next_id: number = 1;
```

## Helpers

```fn
function find_index(id: number): number {
  let i = 0;
  while (i < len(todos)) {
    if (get(at(todos, i), "id") == id) {
      return i;
    }
    i = i + 1;
  }
  return -1;
}
```

```fn
function validate(body: any): string {
  if (type_of(body) != "map") {
    return "body must be a JSON object";
  }
  if (not has(body, "title")) {
    return "title is required";
  }
  if (type_of(get(body, "title")) != "string") {
    return "title must be a string";
  }
  if (len(trim(get(body, "title"))) == 0) {
    return "title must not be empty";
  }
  return "";
}
```

## Routes

```route:GET /todos
return respond(200, todos);
```

```route:GET /todos/:id
let id = int(get(get(req, "params"), "id"));
let i = find_index(id);
if (i < 0) {
  return respond(404, {"error": "todo not found"});
}
return respond(200, at(todos, i));
```

```route:POST /todos
let body = get(req, "body");
let problem = validate(body);
if (problem != "") {
  return respond(400, {"error": problem});
}
let todo = {"id": next_id, "title": trim(get(body, "title")), "done": false};
todos = push(todos, todo);
next_id = next_id + 1;
return respond(201, todo);
```

```route:PUT /todos/:id
let id = int(get(get(req, "params"), "id"));
let i = find_index(id);
if (i < 0) {
  return respond(404, {"error": "todo not found"});
}
let body = get(req, "body");
let problem = validate(body);
if (problem != "") {
  return respond(400, {"error": problem});
}
let todo = put(at(todos, i), "title", trim(get(body, "title")));
if (has(body, "done")) {
  todo = put(todo, "done", get(body, "done"));
}
todos = set_at(todos, i, todo);
return respond(200, todo);
```

```route:DELETE /todos/:id
let id = int(get(get(req, "params"), "id"));
let i = find_index(id);
if (i < 0) {
  return respond(404, {"error": "todo not found"});
}
todos = remove_at(todos, i);
return respond(200, {"deleted": id});
```

```route:GET /health
return respond(200, {"ok": true});
```

## CLI

```command:count
print(str(len(todos)));
```
