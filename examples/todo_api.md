---
mdx: "0.1"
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
todos: list = []
next_id: int = 1
```

## Helpers

```fn:find_index
params: id: int
returns: int
let i = 0
while i < len(todos) do
  if get(at(todos, i), "id") == id then
    return i
  end
  set i = i + 1
end
return -1
```

```fn:validate
params: body: any
returns: string
if type_of(body) != "map" then
  return "body must be a JSON object"
end
if not has(body, "title") then
  return "title is required"
end
if type_of(get(body, "title")) != "string" then
  return "title must be a string"
end
if len(trim(get(body, "title"))) == 0 then
  return "title must not be empty"
end
return ""
```

## Routes

```route:GET /todos
return respond(200, todos)
```

```route:GET /todos/:id
let id = int(get(get(req, "params"), "id"))
let i = find_index(id)
if i < 0 then
  return respond(404, {"error": "todo not found"})
end
return respond(200, at(todos, i))
```

```route:POST /todos
let body = get(req, "body")
let problem = validate(body)
if problem != "" then
  return respond(400, {"error": problem})
end
let todo = {"id": next_id, "title": trim(get(body, "title")), "done": false}
set todos = push(todos, todo)
set next_id = next_id + 1
return respond(201, todo)
```

```route:PUT /todos/:id
let id = int(get(get(req, "params"), "id"))
let i = find_index(id)
if i < 0 then
  return respond(404, {"error": "todo not found"})
end
let body = get(req, "body")
let problem = validate(body)
if problem != "" then
  return respond(400, {"error": problem})
end
let todo = put(at(todos, i), "title", trim(get(body, "title")))
if has(body, "done") then
  set todo = put(todo, "done", get(body, "done"))
end
set todos = set_at(todos, i, todo)
return respond(200, todo)
```

```route:DELETE /todos/:id
let id = int(get(get(req, "params"), "id"))
let i = find_index(id)
if i < 0 then
  return respond(404, {"error": "todo not found"})
end
set todos = remove_at(todos, i)
return respond(200, {"deleted": id})
```

```route:GET /health
return respond(200, {"ok": true})
```

## CLI

```command:count
print(str(len(todos)))
```
