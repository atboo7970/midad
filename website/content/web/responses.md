---
title: Responses
description: The responses module of the midad web library: one place that decides the shape of every answer, so errors are always one field.
---

One place that decides what a response looks like, so every route in a project
answers in the same shape. Errors are always `{"error": "..."}`, so a client
reads one field and knows what happened.

Names are plain because the file is a module: a route calls `responses.ok(...)`,
so nothing needs a prefix to stay out of the way.

| Function | Answers |
| --- | --- |
| `responses.ok(body)` | `200` with the body |
| `responses.created(body)` | `201` with the body |
| `responses.no_content()` | `204` with an empty map |
| `responses.json(status, body)` | any status with the body |
| `responses.bad_request(message)` | `400` with `{"error": message}` |
| `responses.not_found(what)` | `404` with `{"error": "<what> not found"}` |
| `responses.server_error(message)` | `500` with `{"error": message}` |
| `responses.error(status, message)` | any status with `{"error": message}` |

## Every answer, as a map

````midad run responses-example.md
---
midad: "0.1"
module: responses_example
imports:
  - ./responses.md
---

```exec
print(json.stringify(responses.ok({"id": 1})));
print(json.stringify(responses.created({"id": 2})));
print(json.stringify(responses.no_content()));
print(json.stringify(responses.bad_request("`title` is required")));
print(json.stringify(responses.not_found("note")));
print(json.stringify(responses.server_error("boom")));
print(json.stringify(responses.error(418, "teapot")));
print(json.stringify(responses.json(202, {"queued": true})));
```
````

```output
{"body":{"id":1},"status":200}
{"body":{"id":2},"status":201}
{"body":{},"status":204}
{"body":{"error":"`title` is required"},"status":400}
{"body":{"error":"note not found"},"status":404}
{"body":{"error":"boom"},"status":500}
{"body":{"error":"teapot"},"status":418}
{"body":{"queued":true},"status":202}
```

## The module as it ships

```lib lib/midad-web/responses.md
```
