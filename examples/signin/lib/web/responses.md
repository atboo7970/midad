---
midad: "0.1"
module: responses
---

# Responses

One place that decides what a response looks like, so every route in a project
answers in the same shape. Errors are always `{"error": "..."}`, so a client
reads one field and knows what happened.

Names are plain because the file is a module: a route calls `responses.ok(...)`,
so nothing needs a prefix to stay out of the way.

```fn
function json(status: number, body: any): map {
  return respond(status, body);
}

function ok(body: any): map {
  return respond(200, body);
}

function created(body: any): map {
  return respond(201, body);
}

function no_content(): map {
  return respond(204, {});
}

function error(status: number, message: string): map {
  return respond(status, {"error": message});
}

function bad_request(message: string): map {
  return error(400, message);
}

function not_found(what: string): map {
  return error(404, what + " not found");
}

function server_error(message: string): map {
  return error(500, message);
}
```
