---
midad: "0.1"
module: request
---

# Request

Reading a request without writing `get(get(req, "params"), "id")` every time.
Each helper answers with a plain value, so a route stays readable.

```fn
function param(req: map, name: string): string {
  let params = get(req, "params");
  if (type_of(params) != "map") {
    return "";
  }
  if (not has(params, name)) {
    return "";
  }
  return str(get(params, name));
}

function id(req: map, name: string): number {
  return int_or(param(req, name), -1);
}

function body(req: map): map {
  if (not has(req, "body")) {
    return {};
  }
  let b = get(req, "body");
  if (type_of(b) != "map") {
    return {};
  }
  return b;
}

function field(req: map, name: string): option {
  let b = body(req);
  if (not has(b, name)) {
    return None;
  }
  return Some(get(b, name));
}

function text(req: map, name: string): string {
  let v = field(req, name);
  if let Some(x) = v {
    if (type_of(x) == "string") {
      return trim(str(x));
    }
  }
  return "";
}
```
